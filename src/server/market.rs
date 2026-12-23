use anyhow::{ensure, Context, Result};
use serde::Deserialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
const REPO: &str = "lunar-landing/nanuk-resources";
pub(super) fn valid(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && s.bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
        && !matches!(s, "con" | "prn" | "aux" | "nul")
        && !(s.len() == 4
            && (s.starts_with("com") || s.starts_with("lpt"))
            && s.as_bytes()[3].is_ascii_digit())
}
async fn fetch(url: &str, max: usize) -> Result<Vec<u8>> {
    let mut res = reqwest::Client::builder()
        .connect_timeout(std::time::Duration::from_secs(12))
        .https_only(true)
        .user_agent(concat!("Nanuk/", env!("CARGO_PKG_VERSION")))
        .timeout(std::time::Duration::from_secs(90))
        .build()?
        .get(url)
        .header(
            reqwest::header::ACCEPT,
            if url.contains("/releases/assets/") {
                "application/octet-stream"
            } else {
                "*/*"
            },
        )
        .send()
        .await?
        .error_for_status()?;
    let mut data = vec![];
    while let Some(chunk) = res.chunk().await? {
        ensure!(data.len() + chunk.len() <= max, "Download too large");
        data.extend_from_slice(&chunk)
    }
    Ok(data)
}
// Resolve the same official release asset via GitHub's API when the browser URL times out.
async fn release_asset(file: &str, max: usize) -> Result<Vec<u8>> {
    let base = format!("https://api.github.com/repos/{REPO}/releases");
    let bytes = fetch(&format!("{base}/tags/market"), 2 * 1024 * 1024).await?;
    let release: Value = serde_json::from_slice(&bytes)?;
    let id = release["assets"]
        .as_array()
        .and_then(|items| items.iter().find(|a| a["name"] == file))
        .and_then(|a| a["id"].as_u64())
        .context("Release asset missing")?;
    fetch(&format!("{base}/assets/{id}"), max).await
}

pub(super) async fn catalog(kind: &str) -> Result<Vec<Value>> {
    for url in [
        format!("https://raw.githubusercontent.com/{REPO}/main/index.json"),
        format!("https://cdn.jsdelivr.net/gh/{REPO}@main/index.json"),
    ] {
        if let Ok(bytes) = fetch(&url, 2 * 1024 * 1024).await {
            if let Ok(index) = serde_json::from_slice::<Value>(&bytes) {
                if let Some(rows) = index[format!("{kind}s")].as_array() {
                    return Ok(rows.clone());
                }
            }
        }
    }
    anyhow::bail!("无法加载资源清单，请检查网络后重试")
}
#[derive(Deserialize)]
pub(super) struct Selection {
    pub id: String,
    pub version: String,
}
pub(super) async fn package(kind: &str, max: usize, sel: &Selection) -> Result<Vec<u8>> {
    let row = catalog(kind)
        .await?
        .into_iter()
        .find(|p| p["id"] == sel.id && p["version"] == sel.version)
        .context("Refresh catalog")?;
    let url = row["downloadUrl"].as_str().context("Missing URL")?;
    let file = format!("{kind}-{}-{}.zip", sel.id, sel.version);
    ensure!(
        valid(&sel.id)
            && sel.version.bytes().all(|c| c.is_ascii_digit() || c == b'.')
            && url == format!("https://github.com/{REPO}/releases/download/market/{file}"),
        "Invalid market URL"
    );
    let mut attempts = 0;
    let data = loop {
        match fetch(url, max).await {
            Ok(data) => break data,
            Err(e)
                if attempts < 2
                    && e.downcast_ref::<reqwest::Error>().is_some_and(|err| {
                        err.is_connect()
                            || err.is_timeout()
                            || err.is_body()
                            || err.is_request() && !err.is_status()
                            || err.status().is_some_and(|status| status.is_server_error())
                    }) =>
            {
                attempts += 1;
                if attempts == 1 {
                    if let Ok(data) = release_asset(&file, max).await {
                        break data;
                    }
                }
                tokio::time::sleep(std::time::Duration::from_millis(500 * attempts)).await;
            }
            Err(e) => return Err(e),
        }
    };
    let digest: String = Sha256::digest(&data)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    ensure!(row["sha256"] == digest, "SHA-256 mismatch");
    Ok(data)
}
