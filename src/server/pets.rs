//! Pet Pack v1. Only declared WebP files are accessible, never package code.
use super::*;
use anyhow::{ensure, Context};
use axum::extract::{Multipart, Path};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{Cursor, Read},
    path::PathBuf,
    sync::Mutex,
};

const LIMIT: usize = 24 * 1024 * 1024;
const DEFAULTS: [&str; 1] = ["niumou"];
const REPO: &str = "lunar-landing/nanuk-resources";
static STORAGE: Mutex<()> = Mutex::new(());

#[derive(Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Pack {
    spec_version: u8,
    id: String,
    name: String,
    version: String,
    author: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    license: String,
    #[serde(default)]
    source: String,
    #[serde(default)]
    attribution: String,
    #[serde(default)]
    preview: Option<String>,
    animations: BTreeMap<String, String>,
    #[serde(default)]
    extras: Vec<String>,
}

fn valid(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && s.bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
        && !matches!(s, "con" | "prn" | "aux" | "nul")
        && !(s.len() == 4
            && (s.starts_with("com") || s.starts_with("lpt"))
            && s.as_bytes()[3].is_ascii_digit())
}
impl Pack {
    fn files(&self) -> BTreeSet<&str> {
        self.animations
            .values()
            .chain(&self.extras)
            .chain(&self.preview)
            .map(String::as_str)
            .collect()
    }
    fn parse(bytes: &[u8]) -> Result<Self> {
        ensure!(bytes.len() <= 65536, "pet.json too large");
        let p: Self = serde_json::from_slice(bytes)?;
        ensure!(
            p.spec_version == 1
                && valid(&p.id)
                && !p.name.trim().is_empty()
                && !p.author.trim().is_empty(),
            "Invalid pet metadata"
        );
        ensure!(
            p.version.split('.').count() == 3
                && p.version
                    .split('.')
                    .all(|n| n.parse::<u32>().is_ok_and(|v| v.to_string() == n)),
            "Expected x.y.z version"
        );
        ensure!(
            p.animations.len() == 6
                && ["idle", "think", "ans", "done", "fail", "greet"]
                    .iter()
                    .all(|k| p.animations.contains_key(*k)),
            "Missing required animations"
        );
        ensure!(
            p.extras.len() <= 32
                && p.files()
                    .iter()
                    .all(|f| f.strip_suffix(".webp").is_some_and(valid)),
            "Invalid WebP filename"
        );
        Ok(p)
    }
}
#[cfg(test)]
fn root() -> PathBuf {
    static DIR: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    DIR.get_or_init(|| std::env::temp_dir().join(format!("nanuk-pets-{}", uuid::Uuid::new_v4())))
        .clone()
}
#[cfg(not(test))]
fn root() -> PathBuf {
    crate::config::global_config_dir().join("pets")
}
fn load(id: &str) -> Result<Pack> {
    ensure!(valid(id), "Invalid pet ID");
    let p = match id {
        "bear" => anyhow::bail!("Retired pet ID"),
        "niumou" => Pack::parse(include_bytes!("../../ui/public/pet/niumou/pet.json"))?,
        _ => {
            let dir = root().join(id);
            ensure!(!dir.is_symlink(), "Invalid directory");
            let p = Pack::parse(&fs::read(dir.join("pet.json"))?)?;
            ensure!(
                p.files().iter().all(|f| dir.join(f).is_file()),
                "Missing assets"
            );
            p
        }
    };
    ensure!(p.id == id, "ID mismatch");
    Ok(p)
}
pub(super) fn installed(id: &str) -> bool {
    let _guard = STORAGE.lock().unwrap();
    load(id).is_ok()
}
fn describe(p: Pack) -> Value {
    let mut data = json!(p);
    data["builtin"] = json!(DEFAULTS.contains(&p.id.as_str()));
    data["base"] = if DEFAULTS.contains(&p.id.as_str()) {
        json!(format!("/pet/{}/", p.id))
    } else {
        json!(format!("/api/pets/{}/assets/", p.id))
    };
    data
}
async fn list() -> Json<Vec<Value>> {
    let _guard = STORAGE.lock().unwrap();
    let mut packs: Vec<_> = DEFAULTS.iter().filter_map(|id| load(id).ok()).collect();
    for entry in fs::read_dir(root()).into_iter().flatten().flatten() {
        let id = entry.file_name();
        let id = id.to_string_lossy();
        if !DEFAULTS.contains(&id.as_ref()) {
            if let Ok(p) = load(&id) {
                packs.push(p)
            }
        }
    }
    Json(packs.into_iter().map(describe).collect())
}
async fn asset(Path((id, name)): Path<(String, String)>) -> Response {
    let _guard = STORAGE.lock().unwrap();
    if !DEFAULTS.contains(&id.as_str())
        && load(&id).is_ok_and(|p| p.files().contains(name.as_str()))
    {
        let path = root().join(id).join(name);
        if !path.is_symlink() {
            if let Ok(data) = fs::read(path) {
                return (
                    [
                        ("content-type", "image/webp"),
                        ("cache-control", "no-store"),
                        ("x-content-type-options", "nosniff"),
                    ],
                    data,
                )
                    .into_response();
            }
        }
    }
    StatusCode::NOT_FOUND.into_response()
}

fn unpack(data: &[u8]) -> Result<(Pack, BTreeMap<String, Vec<u8>>)> {
    ensure!(data.len() <= LIMIT, "ZIP exceeds 24 MiB");
    let mut archive = zip::ZipArchive::new(Cursor::new(data))?;
    ensure!(archive.len() <= 41, "Too many entries");
    let mut files = BTreeMap::new();
    let mut prefix = None;
    let mut remaining = LIMIT;
    for i in 0..archive.len() {
        let file = archive.by_index(i)?;
        ensure!(
            !file.is_symlink() && file.enclosed_name().is_some(),
            "Invalid ZIP path"
        );
        let (dir, name) = file.name().split_once('/').unwrap_or(("", file.name()));
        ensure!(
            (dir.is_empty() && !file.name().contains('/')) || valid(dir),
            "Invalid directory"
        );
        ensure!(
            prefix.get_or_insert(dir.to_owned()) == dir,
            "Mixed directories"
        );
        if file.is_dir() {
            ensure!(name.is_empty(), "Nested folder");
            continue;
        }
        ensure!(
            name == "pet.json" || name.strip_suffix(".webp").is_some_and(valid),
            "Only pet.json and WebP allowed"
        );
        let key = name.to_string();
        let max = if name == "pet.json" {
            65536.min(remaining)
        } else {
            remaining
        };
        let mut bytes = Vec::new();
        file.take(max as u64 + 1).read_to_end(&mut bytes)?;
        ensure!(bytes.len() <= max, "Package too large");
        remaining -= bytes.len();
        if key != "pet.json" {
            ensure!(
                bytes.len() >= 20
                    && &bytes[..4] == b"RIFF"
                    && &bytes[8..12] == b"WEBP"
                    && matches!(&bytes[12..16], b"VP8X" | b"VP8 " | b"VP8L")
                    && u32::from_le_bytes(bytes[4..8].try_into()?) as usize == bytes.len() - 8,
                "Invalid WebP"
            );
        }
        ensure!(files.insert(key, bytes).is_none(), "Duplicate file");
    }
    let p = Pack::parse(files.get("pet.json").context("Missing pet.json")?)?;
    ensure!(p.id != "bear" && !DEFAULTS.contains(&p.id.as_str()), "Built-in pet");
    let expected = p.files();
    ensure!(
        files.len() == expected.len() + 1 && expected.iter().all(|f| files.contains_key(*f)),
        "Files do not match manifest"
    );
    Ok((p, files))
}

fn install(data: Vec<u8>, expected: Option<(String, String)>) -> Result<Value> {
    let (p, files) = unpack(&data)?;
    if let Some((id, v)) = expected {
        ensure!(p.id == id && p.version == v, "Unexpected pack")
    }
    let _guard = STORAGE.lock().unwrap();
    let base = root();
    fs::create_dir_all(&base)?;
    let dest = base.join(&p.id);
    let stage = base.join(format!(".tmp-{}", uuid::Uuid::new_v4()));
    let old = base.join(format!(".old-{}", uuid::Uuid::new_v4()));
    let replace = dest.try_exists()?;
    if replace {
        load(&p.id)?;
    }
    fs::create_dir(&stage)?;
    let result = (|| -> Result<()> {
        for (file, bytes) in files {
            fs::write(stage.join(file), bytes)?;
        }
        if replace {
            fs::rename(&dest, &old)?;
        }
        if let Err(e) = fs::rename(&stage, &dest) {
            if replace {
                fs::rename(&old, &dest)?;
            }
            return Err(e.into());
        }
        if replace {
            let _ = fs::remove_dir_all(old);
        }
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_dir_all(stage);
    }
    result?;
    Ok(describe(p))
}
fn reply(r: Result<Value>) -> Response {
    match r {
        Ok(v) => Json(v).into_response(),
        Err(e) => bad_request(&e.to_string()),
    }
}
async fn save(data: Vec<u8>, expected: Option<(String, String)>) -> Response {
    reply(
        tokio::task::spawn_blocking(move || install(data, expected))
            .await
            .unwrap_or_else(|e| Err(e.into())),
    )
}
async fn upload(mut form: Multipart) -> Response {
    if let Ok(Some(field)) = form.next_field().await {
        if let Ok(bytes) = field.bytes().await {
            return save(bytes.to_vec(), None).await;
        }
    }
    bad_request("Expected a ZIP file (24 MiB max)")
}
async fn remove(Path(id): Path<String>) -> Response {
    reply((|| {
        let _guard = STORAGE.lock().unwrap();
        ensure!(!DEFAULTS.contains(&id.as_str()), "Built-in pet");
        load(&id)?;
        ensure!(
            crate::config::Config::load()?
                .pet
                .and_then(|p| p.character)
                .as_deref()
                != Some(&id),
            "Switch pets before removing"
        );
        fs::remove_dir_all(root().join(id))?;
        Ok(json!({}))
    })())
}

async fn fetch(url: &str, max: usize) -> Result<Vec<u8>> {
    let mut res = reqwest::Client::builder()
        .connect_timeout(std::time::Duration::from_secs(12))
        .https_only(true)
        .timeout(std::time::Duration::from_secs(90))
        .build()?
        .get(url)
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
async fn catalog() -> Result<Vec<Value>> {
    for url in [
        format!("https://raw.githubusercontent.com/{REPO}/main/index.json"),
        format!("https://cdn.jsdelivr.net/gh/{REPO}@main/index.json"),
    ] {
        if let Ok(bytes) = fetch(&url, 2 * 1024 * 1024).await {
            if let Ok(index) = serde_json::from_slice::<Value>(&bytes) {
                if let Some(pets) = index["pets"].as_array() {
                    return Ok(pets.clone());
                }
            }
        }
    }
    anyhow::bail!("Cannot load Nanuk pet catalog")
}
async fn market() -> Response {
    reply(catalog().await.map(Value::Array))
}
#[derive(Deserialize)]
struct Selection {
    id: String,
    version: String,
}
async fn package(sel: &Selection) -> Result<Vec<u8>> {
    let row = catalog()
        .await?
        .into_iter()
        .find(|p| p["id"] == sel.id && p["version"] == sel.version)
        .context("Refresh catalog")?;
    let url = row["downloadUrl"].as_str().context("Missing URL")?;
    let file = format!("pet-{}-{}.zip", sel.id, sel.version);
    ensure!(
        valid(&sel.id)
            && sel.version.bytes().all(|c| c.is_ascii_digit() || c == b'.')
            && url == format!("https://github.com/{REPO}/releases/download/market/{file}"),
        "Invalid market URL"
    );
    let data = fetch(url, LIMIT).await?;
    let digest: String = Sha256::digest(&data)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    ensure!(row["sha256"] == digest, "SHA-256 mismatch");
    Ok(data)
}

async fn download(Json(sel): Json<Selection>) -> Response {
    match package(&sel).await {
        Ok(data) => save(data, Some((sel.id, sel.version))).await,
        Err(e) => reply(Err(e)),
    }
}
pub fn routes() -> Router {
    Router::new()
        .route("/api/pets", get(list))
        .route("/api/pets/install", post(upload))
        .route("/api/pets/market", get(market))
        .route("/api/pets/market/install", post(download))
        .route("/api/pets/{id}", delete(remove))
        .route("/api/pets/{id}/assets/{name}", get(asset))
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    fn sample(extra: Option<&str>) -> Vec<u8> {
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let mut p = load("niumou").unwrap();
        p.id = "demo".into();
        let options = zip::write::SimpleFileOptions::default();
        zip.start_file("demo/pet.json", options).unwrap();
        zip.write_all(&serde_json::to_vec(&p).unwrap()).unwrap();
        for name in p.files().into_iter().chain(extra) {
            zip.start_file(format!("demo/{name}"), options).unwrap();
            zip.write_all(include_bytes!("../../ui/public/pet/niumou/idle.webp"))
                .unwrap();
        }
        zip.finish().unwrap().into_inner()
    }
    #[test]
    fn pet_pack_validation() {
        for id in DEFAULTS {
            assert!(installed(id))
        }
        assert_eq!(unpack(&sample(None)).unwrap().0.id, "demo");
        for name in ["x.js", "../idle.webp", "extra.webp", "con.webp"] {
            assert!(unpack(&sample(Some(name))).is_err());
        }
        assert!(!installed("bear"));
        assert!(!installed("../niumou"));
        let mut p = load("niumou").unwrap();
        p.animations.remove("think");
        assert!(Pack::parse(&serde_json::to_vec(&p).unwrap()).is_err());
    }
    #[tokio::test]
    async fn pet_install_replace_and_serve() {
        let data = sample(None);
        let selected = Some(("demo".to_string(), "1.0.0".to_string()));
        install(data.clone(), selected.clone()).unwrap();
        assert!(installed("demo"));
        install(data.clone(), selected).unwrap();
        assert!(install(data, Some(("different".into(), "1.0.0".into()))).is_err());
        assert_eq!(
            asset(Path(("demo".into(), "idle.webp".into())))
                .await
                .status(),
            StatusCode::OK
        );
        assert_eq!(
            asset(Path(("demo".into(), "pet.json".into())))
                .await
                .status(),
            StatusCode::NOT_FOUND
        );
        assert_eq!(
            remove(Path("niumou".into())).await.status(),
            StatusCode::BAD_REQUEST
        );
        fs::remove_dir_all(root()).unwrap();
    }
    #[test]
    fn pet_market_fixtures() {
        if let Some(dir) = std::env::var_os("NANUK_PET_FIXTURES") {
            let mut count = 0;
            for entry in fs::read_dir(dir).unwrap().flatten() {
                if entry.file_name().to_string_lossy().starts_with("pet-") {
                    let (pack, _) = unpack(&fs::read(entry.path()).unwrap()).unwrap();
                    assert!(!pack.license.is_empty());
                    count += 1;
                }
            }
            assert!(count >= 2);
        }
    }
}
