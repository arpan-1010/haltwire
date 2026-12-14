mod queries;

use std::sync::Arc;

use axum::{
    extract::{Query, State},
    http::StatusCode,
    routing::get,
    Json, Router,
};
use queries::{AlertRow, Stats};
use rusqlite::{Connection, OpenFlags};
use serde::Deserialize;

type Db = Arc<str>;
type ApiError = (StatusCode, &'static str);

const UNAVAILABLE: ApiError = (StatusCode::SERVICE_UNAVAILABLE, "database unavailable");

#[derive(Deserialize)]
struct AlertQuery {
    severity: Option<String>,
    limit: Option<u32>,
}

async fn read<T, F>(db: Db, query: F) -> Result<Json<T>, ApiError>
where
    T: Send + 'static,
    F: FnOnce(&Connection) -> rusqlite::Result<T> + Send + 'static,
{
    tokio::task::spawn_blocking(move || {
        let conn = Connection::open_with_flags(&*db, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        query(&conn)
    })
    .await
    .map_err(|_| UNAVAILABLE)?
    .map(Json)
    .map_err(|e| {
        eprintln!("query failed: {e}");
        UNAVAILABLE
    })
}

async fn alerts(State(db): State<Db>, Query(q): Query<AlertQuery>) -> Result<Json<Vec<AlertRow>>, ApiError> {
    let limit = q.limit.unwrap_or(100).clamp(1, 500);
    read(db, move |c| queries::alerts(c, q.severity.as_deref(), limit)).await
}

async fn stats(State(db): State<Db>) -> Result<Json<Stats>, ApiError> {
    read(db, queries::stats).await
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let db: Db = std::env::var("DB_PATH").unwrap_or_else(|_| "haltwire.db".into()).into();
    let bind = std::env::var("BIND").unwrap_or_else(|_| "127.0.0.1:4000".into());

    let app = Router::new()
        .route("/api/alerts", get(alerts))
        .route("/api/stats", get(stats))
        .with_state(db);

    let listener = tokio::net::TcpListener::bind(&bind).await?;
    println!("API listening on http://{bind}");
    axum::serve(listener, app).await?;
    Ok(())
}