//! "Import from Stremio": list the stream addons installed in the Stremio desktop app on
//! this Mac, so the user can pick one (e.g. their AIOStreams config) instead of copying
//! its link by hand. Read-only; only runs when the user clicks the button in Settings.

use std::path::{Path, PathBuf};

use rusqlite::{Connection, OpenFlags};
use serde::Serialize;

#[derive(Serialize, Debug, PartialEq)]
pub struct StremioAddon {
    pub name: String,
    pub url: String,
    pub host: String,
    /// Looks like an AIOStreams instance (the kind Mio understands best).
    pub aiostreams: bool,
}

/// Stremio's WebKit local-storage databases (Stremio 5 and older bundle ids).
fn candidate_dbs() -> Vec<PathBuf> {
    let Some(home) = std::env::var_os("HOME") else { return vec![] };
    let base = Path::new(&home).join("Library/WebKit");
    let pattern = format!("{}/*stremio*/WebsiteData/Default/*/*/LocalStorage/localstorage.sqlite3", base.display());
    glob::glob(&pattern).map(|g| g.flatten().collect()).unwrap_or_default()
}

fn decode(v: rusqlite::types::Value) -> Option<String> {
    match v {
        // WebKit stores values as UTF-16LE blobs.
        rusqlite::types::Value::Blob(b) => {
            let u16s: Vec<u16> = b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
            String::from_utf16(&u16s).ok()
        }
        rusqlite::types::Value::Text(t) => Some(t),
        _ => None,
    }
}

pub fn read_addons(db: &Path) -> Result<Vec<StremioAddon>, String> {
    let conn = Connection::open_with_flags(db, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX)
        .map_err(|e| e.to_string())?;
    let profile: rusqlite::types::Value = conn
        .query_row("SELECT value FROM ItemTable WHERE key = 'profile'", [], |r| r.get(0))
        .map_err(|_| "no Stremio profile found".to_string())?;
    let json = decode(profile).ok_or("unreadable Stremio profile")?;
    let v: serde_json::Value = serde_json::from_str(&json).map_err(|e| e.to_string())?;
    let addons = v.get("addons").and_then(|a| a.as_array()).cloned().unwrap_or_default();

    let mut out = vec![];
    for a in addons {
        let url = a.get("transportUrl").and_then(|u| u.as_str()).unwrap_or_default().to_string();
        let manifest = a.get("manifest").cloned().unwrap_or_default();
        let name = manifest.get("name").and_then(|n| n.as_str()).unwrap_or("Addon").to_string();
        let provides_streams = manifest
            .get("resources")
            .and_then(|r| r.as_array())
            .map(|rs| {
                rs.iter().any(|r| r.as_str() == Some("stream") || r.get("name").and_then(|n| n.as_str()) == Some("stream"))
            })
            .unwrap_or(false);
        let host = url.split('/').nth(2).unwrap_or_default().to_string();
        // Only remote stream addons; skip Stremio's local server and built-ins with no debrid links.
        let local = host.starts_with("127.0.0.1") || host.starts_with("localhost");
        let builtin = ["watchhub.strem.io", "caching.stremio.net"].contains(&host.as_str());
        if !provides_streams || local || builtin || !url.starts_with("http") {
            continue;
        }
        let id = manifest.get("id").and_then(|i| i.as_str()).unwrap_or_default();
        let aiostreams = host.contains("aiostreams") || id.contains("aiostreams") || url.contains("/stremio/");
        out.push(StremioAddon { name, url, host, aiostreams });
    }
    out.sort_by_key(|a| !a.aiostreams);
    Ok(out)
}

#[tauri::command]
pub async fn stremio_stream_addons() -> Result<Vec<StremioAddon>, String> {
    let dbs = candidate_dbs();
    if dbs.is_empty() {
        return Err("Stremio for Mac doesn't seem to be installed (or hasn't been opened yet).".into());
    }
    let mut all = vec![];
    for db in dbs {
        if let Ok(list) = read_addons(&db) {
            for a in list {
                if !all.iter().any(|b: &StremioAddon| b.url == a.url) {
                    all.push(a);
                }
            }
        }
    }
    if all.is_empty() {
        return Err("No stream addons found in Stremio.".into());
    }
    Ok(all)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Builds a fake Stremio local-storage DB exactly like WebKit writes it.
    fn fake_db(dir: &Path) -> PathBuf {
        let path = dir.join("localstorage.sqlite3");
        let conn = Connection::open(&path).unwrap();
        conn.execute("CREATE TABLE ItemTable (key TEXT UNIQUE ON CONFLICT REPLACE, value BLOB NOT NULL ON CONFLICT FAIL)", [])
            .unwrap();
        let profile = serde_json::json!({ "addons": [
            { "transportUrl": "https://v3-cinemeta.strem.io/manifest.json",
              "manifest": { "id": "com.linvo.cinemeta", "name": "Cinemeta", "resources": ["catalog", "meta"] } },
            { "transportUrl": "https://watchhub.strem.io/manifest.json",
              "manifest": { "name": "WatchHub", "resources": ["stream"] } },
            { "transportUrl": "http://127.0.0.1:11470/local-addon/manifest.json",
              "manifest": { "name": "Local Files", "resources": ["meta", "stream"] } },
            { "transportUrl": "https://torrentio.strem.fun/manifest.json",
              "manifest": { "id": "com.stremio.torrentio.addon", "name": "Torrentio",
                            "resources": [{ "name": "stream", "types": ["movie"] }] } },
            { "transportUrl": "https://aiostreams.example.test/stremio/abc/def/manifest.json",
              "manifest": { "id": "com.aiostreams.viren070", "name": "SELection",
                            "resources": ["stream", "catalog", "meta", "subtitles"] } }
        ]});
        let utf16: Vec<u8> = profile.to_string().encode_utf16().flat_map(|c| c.to_le_bytes()).collect();
        conn.execute("INSERT INTO ItemTable (key, value) VALUES ('profile', ?1)", [utf16]).unwrap();
        path
    }

    #[test]
    fn lists_remote_stream_addons_aiostreams_first() {
        let dir = std::env::temp_dir().join(format!("mio-stremio-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let addons = read_addons(&fake_db(&dir)).unwrap();
        std::fs::remove_dir_all(&dir).ok();
        let names: Vec<_> = addons.iter().map(|a| (a.name.as_str(), a.aiostreams)).collect();
        assert_eq!(names, vec![("SELection", true), ("Torrentio", false)]);
        assert_eq!(addons[0].url, "https://aiostreams.example.test/stremio/abc/def/manifest.json");
    }
}
