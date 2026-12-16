/// Posts to a Discord webhook. Mentions are disabled so alert text can never ping anyone.
pub async fn discord(client: &reqwest::Client, url: &str, text: &str) -> anyhow::Result<()> {
    let content: String = text.chars().take(1900).collect();
    client
        .post(url)
        .json(&serde_json::json!({ "content": content, "allowed_mentions": { "parse": [] } }))
        .send()
        .await?
        .error_for_status()?;
    Ok(())
}