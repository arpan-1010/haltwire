mod demo;
mod explain;
mod queries;
mod ratelimit;

use std::{
    collections::HashMap,
    net::SocketAddr,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use anyhow::{Context, Result};
use axum::{
    extract::{ConnectInfo, Query, Request, State},
    http::{header, StatusCode},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use demo::{DemoConfig, Scenario, Step};
use explain::{Explanation, LlmConfig};
use queries::{AlertRow, Stats};
use rusqlite::{Connection, OpenFlags};
use serde::{Deserialize, Serialize};

struct AppState {
    db: Arc<str>,
    guardian_db: Arc<str>,
    http: reqwest::Client,
    llm: Option<LlmConfig>,
    demo: Option<DemoConfig>,
    cache: Mutex<HashMap<(String, String), Explanation>>,
    limiter: ratelimit::Limiter,
    limits: ratelimit::Limits,
}

type Shared = Arc<AppState>;
type ApiError = (StatusCode, String);

fn unavailable() -> ApiError {
    (StatusCode::SERVICE_UNAVAILABLE, "database unavailable".into())
}

async fn read<T, F>(db: Arc<str>, query: F) -> Result<T, ApiError>
where
    T: Send + 'static,
    F: FnOnce(&Connection) -> rusqlite::Result<T> + Send + 'static,
{
    tokio::task::spawn_blocking(move || {
        let conn = Connection::open_with_flags(&*db, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        query(&conn)
    })
    .await
    .map_err(|_| unavailable())?
    .map_err(|e| {
        eprintln!("query failed: {e}");
        unavailable()
    })
}

#[derive(Deserialize)]
struct AlertQuery {
    severity: Option<String>,
    limit: Option<u32>,
}

async fn alerts(State(s): State<Shared>, Query(q): Query<AlertQuery>) -> Result<Json<Vec<AlertRow>>, ApiError> {
    let limit = q.limit.unwrap_or(100).clamp(1, 500);
    read(s.db.clone(), move |c| queries::alerts(c, q.severity.as_deref(), limit)).await.map(Json)
}

async fn stats(State(s): State<Shared>) -> Result<Json<Stats>, ApiError> {
    read(s.db.clone(), queries::stats).await.map(Json)
}

#[derive(Serialize)]
struct PublicConfig {
    demo: bool,
    llm: bool,
}

async fn config(State(s): State<Shared>) -> Json<PublicConfig> {
    Json(PublicConfig { demo: s.demo.is_some(), llm: s.llm.is_some() })
}

#[derive(Deserialize)]
struct ExplainQuery {
    tx: String,
    target: String,
}

async fn explain(State(s): State<Shared>, Query(q): Query<ExplainQuery>) -> Result<Json<Explanation>, ApiError> {
    let key = (q.tx.clone(), q.target.clone());
    let cached = s.cache.lock().unwrap().get(&key).cloned();
    if let Some(hit) = cached {
        return Ok(Json(hit));
    }

    let facts = read(s.db.clone(), move |c| queries::facts(c, &q.tx, &q.target))
        .await?
        .ok_or((StatusCode::NOT_FOUND, "unknown incident".to_string()))?;

    let template = || Explanation { source: "template", text: explain::fallback(&facts), model: None };
    let explanation = match &s.llm {
        Some(cfg) => match explain::ask(&s.http, cfg, &facts).await {
            Ok(text) => Explanation { source: "llm", text, model: Some(cfg.model.clone()) },
            Err(e) => {
                eprintln!("llm failed, using template: {e:#}");
                template()
            }
        },
        None => template(),
    };
    if explanation.source == "llm" {
        s.cache.lock().unwrap().insert(key, explanation.clone());
    }
    Ok(Json(explanation))
}

#[derive(Deserialize)]
struct SimulateRequest {
    scenario: String,
}

async fn simulate(State(s): State<Shared>, Json(req): Json<SimulateRequest>) -> Result<Json<Vec<Step>>, ApiError> {
    let demo = s.demo.as_ref().ok_or((StatusCode::NOT_FOUND, "demo mode is disabled".to_string()))?;
    let scenario = Scenario::parse(&req.scenario).ok_or((StatusCode::BAD_REQUEST, "unknown scenario".to_string()))?;
    demo::run(&s.http, demo, scenario)
        .await
        .map(Json)
        .map_err(|e| (StatusCode::BAD_GATEWAY, format!("{e:#}")))
}

#[derive(Serialize)]
struct Health {
    watcher_age_seconds: Option<i64>,
    guardian_age_seconds: Option<i64>,
}

fn unix_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

async fn health(State(s): State<Shared>) -> Result<Json<Health>, ApiError> {
    let now = unix_now();
    let watcher = read(s.db.clone(), queries::watcher_beat).await?;
    let guardian = if std::path::Path::new(&*s.guardian_db).exists() {
        read(s.guardian_db.clone(), queries::guardian_beat).await.ok().flatten()
    } else {
        None
    };
    let age = |beat: Option<i64>| beat.map(|b| (now - b).max(0));
    Ok(Json(Health { watcher_age_seconds: age(watcher), guardian_age_seconds: age(guardian) }))
}

#[derive(Deserialize)]
struct ActionQuery {
    limit: Option<u32>,
}

/// Empty until the guardian has run. Never an error, so the dashboard stays quiet without one.
async fn actions(State(s): State<Shared>, Query(q): Query<ActionQuery>) -> Json<Vec<queries::ActionRow>> {
    if !std::path::Path::new(&*s.guardian_db).exists() {
        return Json(Vec::new());
    }
    let limit = q.limit.unwrap_or(200).clamp(1, 500);
    Json(read(s.guardian_db.clone(), move |c| queries::actions(c, limit)).await.unwrap_or_default())
}

fn client_ip(req: &Request, peer: SocketAddr, trust_forwarded: bool) -> String {
    if trust_forwarded {
        if let Some(first) = req
            .headers()
            .get("x-forwarded-for")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.split(',').next())
        {
            return first.trim().to_string();
        }
    }
    peer.ip().to_string()
}

/// Limits the two expensive endpoints. Everything else passes straight through.
async fn rate_limit(
    State(s): State<Shared>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    req: Request,
    next: Next,
) -> Response {
    let ip = client_ip(&req, peer, s.limits.trust_forwarded);
    let now = Instant::now();
    let minute = Duration::from_secs(60);
    let verdict = match req.uri().path() {
        "/api/explain" => s
            .limiter
            .check(&format!("explain:{ip}"), s.limits.explain_per_min, minute, now)
            .and_then(|_| {
                s.limiter.check("explain:*", s.limits.explain_global_per_hour, Duration::from_secs(3600), now)
            }),
        "/api/simulate" => s.limiter.check(&format!("simulate:{ip}"), s.limits.simulate_per_min, minute, now),
        _ => Ok(()),
    };
    match verdict {
        Ok(()) => next.run(req).await,
        Err(wait) => (
            StatusCode::TOO_MANY_REQUESTS,
            [(header::RETRY_AFTER, wait.to_string())],
            format!("rate limit reached, retry in {wait} s"),
        )
            .into_response(),
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    let _ = dotenvy::dotenv(); // loads .env from the current directory or a parent
    let var = |k: &str| std::env::var(k).ok();
    let llm = var("LLM_BASE_URL")
        .map(|base_url| -> Result<LlmConfig> {
            Ok(LlmConfig {
                base_url,
                model: var("LLM_MODEL").context("set LLM_MODEL when LLM_BASE_URL is set")?,
                api_key: var("LLM_API_KEY"),
            })
        })
        .transpose()?;

    let state = Arc::new(AppState {
        db: var("DB_PATH").unwrap_or_else(|| "haltwire.db".into()).into(),
        guardian_db: var("GUARDIAN_DB").unwrap_or_else(|| "guardian.db".into()).into(),
        http: reqwest::Client::new(),
        llm,
        demo: DemoConfig::from_env()?,
        cache: Mutex::new(HashMap::new()),
        limiter: ratelimit::Limiter::new(),
        limits: ratelimit::Limits::from_env(|k| std::env::var(k).ok()),
    });
    println!("llm {}, demo mode {}", state.llm.is_some(), state.demo.is_some());

    let bind = var("BIND").unwrap_or_else(|| "127.0.0.1:4000".into());
    let app = Router::new()
        .route("/api/alerts", get(alerts))
        .route("/api/stats", get(stats))
        .route("/api/config", get(config))
        .route("/api/explain", get(explain))
        .route("/api/simulate", post(simulate))
        .route("/api/health", get(health))
        .route("/api/actions", get(actions))
        .with_state(state.clone())
        .layer(middleware::from_fn_with_state(state, rate_limit));

    let listener = tokio::net::TcpListener::bind(&bind).await?;
    println!("API listening on http://{bind}");
    axum::serve(listener, app.into_make_service_with_connect_info::<SocketAddr>()).await?;
    Ok(())
}