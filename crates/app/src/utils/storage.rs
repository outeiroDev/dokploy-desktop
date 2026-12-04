//! ≈ `localStorage`: preferencias da UI (orde, filtros...) gardadas en
//! `$XDG_CONFIG_HOME/dokploy-desk/storage.json` (ou `~/.config/...`).

use std::collections::BTreeMap;
use std::path::PathBuf;

fn path() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(base.join("dokploy-desk").join("storage.json"))
}

fn load() -> BTreeMap<String, String> {
    path()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

/// `localStorage.getItem(key)`
pub fn get(key: &str) -> Option<String> {
    load().remove(key)
}

/// `localStorage.setItem(key, value)`. Os erros de escritura ignóranse, coma no navegador.
pub fn set(key: &str, value: &str) {
    let Some(path) = path() else { return };
    let mut all = load();
    all.insert(key.to_string(), value.to_string());
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(json) = serde_json::to_string_pretty(&all) {
        let _ = std::fs::write(path, json);
    }
}
