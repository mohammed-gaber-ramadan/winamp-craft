//! One-file backup of playlists, radio favorites, custom EQ presets, themes and preferences,
//! for moving Winamp Craft to another PC. Works on the saved-settings JSON so new settings
//! fields are carried along without touching this file.
use serde_json::{json, Map, Value};

pub const FORMAT: &str = "winamp-craft-backup";
pub const VERSION: u64 = 1;
pub const EXTENSION: &str = "wcbackup";

/// Preferences carried in a backup. Machine-specific paths (Karaoke runtime, library cache) stay out.
pub const PREFERENCES: &[&str] = &[
    "volume", "balance", "bands", "preamp", "eq_on", "shuffle", "repeat", "scale", "eq_visible", "pl_visible",
    "theme", "theme_custom", "close_to_tray", "resume_on_launch", "replay_gain", "crossfade", "output",
    "karaoke_mode", "karaoke_level", "karaoke_cpu", "language", "mini_on_top", "sleep_fade", "sleep_fade_secs", "sleep_minutes",
];
/// Named collections: backup key and settings key.
const COLLECTIONS: &[(&str, &str)] = &[("playlists", "playlists"), ("favorites", "stations"), ("custom_eq", "custom_eq"), ("themes", "user_themes")];

#[derive(Debug, Default, PartialEq)]
pub struct Summary { pub playlists: usize, pub queue: usize, pub favorites: usize, pub custom_eq: usize, pub themes: usize, pub preferences: usize, pub folders: usize, pub created: u64, pub app_version: String }

pub fn export(settings: &Value, app_version: &str) -> Value {
    let preferences: Map<String, Value> = PREFERENCES.iter().filter_map(|k| settings.get(*k).map(|v| (k.to_string(), v.clone()))).collect();
    let mut backup = json!({
        "format": FORMAT, "version": VERSION, "app_version": app_version,
        "created": std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0),
        "queue": settings.get("tracks").cloned().unwrap_or(json!([])),
        "folders": settings.get("folders").cloned().unwrap_or(json!([])),
        "preferences": preferences,
    });
    for (name, key) in COLLECTIONS { backup[*name] = settings.get(*key).cloned().unwrap_or(json!({})); }
    backup
}

fn count(v: &Value, key: &str) -> usize { v.get(key).map(|v| v.as_object().map(|o| o.len()).or(v.as_array().map(|a| a.len())).unwrap_or(0)).unwrap_or(0) }

/// Check that a file is a Winamp Craft backup and say what it holds.
pub fn inspect(bytes: &[u8]) -> Result<(Value, Summary), String> {
    if bytes.len() > 256 * 1024 * 1024 { return Err("This backup file is too large.".into()); }
    let v: Value = serde_json::from_slice(bytes).map_err(|_| "This isn't a Winamp Craft backup file.".to_string())?;
    if v.get("format").and_then(Value::as_str) != Some(FORMAT) { return Err("This isn't a Winamp Craft backup file.".into()); }
    let version = v.get("version").and_then(Value::as_u64).unwrap_or(0);
    if version == 0 || version > VERSION { return Err("This backup was made by a newer Winamp Craft. Update the player and try again.".into()); }
    for (name, _) in COLLECTIONS { if v.get(*name).is_some_and(|c| !c.is_object()) { return Err("The backup file is damaged.".into()); } }
    for name in ["queue", "folders"] { if v.get(name).is_some_and(|c| !c.is_array()) { return Err("The backup file is damaged.".into()); } }
    if v.get("preferences").is_some_and(|c| !c.is_object()) { return Err("The backup file is damaged.".into()); }
    let summary = Summary {
        playlists: count(&v, "playlists"), queue: count(&v, "queue"), favorites: count(&v, "favorites"), custom_eq: count(&v, "custom_eq"),
        themes: count(&v, "themes"), preferences: count(&v, "preferences"), folders: count(&v, "folders"),
        created: v.get("created").and_then(Value::as_u64).unwrap_or(0), app_version: v.get("app_version").and_then(Value::as_str).unwrap_or("").to_owned(),
    };
    Ok((v, summary))
}

/// Put a backup into the settings JSON. `replace` swaps the collections and the playing queue;
/// otherwise backup items are added and same-named items take the backup's version.
pub fn apply(settings: &mut Value, backup: &Value, replace: bool, preferences: bool) {
    for (name, key) in COLLECTIONS {
        let Some(items) = backup.get(*name).and_then(Value::as_object) else { continue };
        if replace || !settings.get(*key).is_some_and(Value::is_object) { settings[*key] = json!({}); }
        let target = settings[*key].as_object_mut().unwrap();
        for (k, v) in items { target.insert(k.clone(), v.clone()); }
    }
    if replace { if let Some(queue) = backup.get("queue").filter(|q| q.is_array()) { settings["tracks"] = queue.clone(); settings["current_track"] = Value::Null; settings["position"] = json!(0.); } }
    if let Some(folders) = backup.get("folders").and_then(Value::as_array) {
        if !settings.get("folders").is_some_and(Value::is_array) { settings["folders"] = json!([]); }
        let target = settings["folders"].as_array_mut().unwrap();
        for f in folders { if !target.contains(f) { target.push(f.clone()); } }
    }
    if preferences {
        if let Some(prefs) = backup.get("preferences").and_then(Value::as_object) {
            for (k, v) in prefs { if PREFERENCES.contains(&k.as_str()) { settings[k.as_str()] = v.clone(); } }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample() -> Value {
        json!({"volume": 0.4, "theme": 3, "karaoke_python": "C:/private/python.exe", "language": "arabic",
               "playlists": {"Road trip": [{"path": "C:/Music/a.mp3", "title": "A", "duration": 1.0, "demo": 0}]},
               "stations": {"Jazz": "https://radio.example/jazz"}, "custom_eq": {"Bass": {"bands": [1.0,0,0,0,0,0,0,0,0,0], "preamp": -1.0}},
               "user_themes": {}, "tracks": [{"path": null, "title": "Demo", "duration": 32.0, "demo": 0}], "folders": ["C:/Music"]})
    }
    #[test]
    fn export_keeps_collections_and_preferences_but_not_machine_paths() {
        let backup = export(&sample(), "0.4.0");
        let bytes = serde_json::to_vec(&backup).unwrap();
        let (v, s) = inspect(&bytes).unwrap();
        assert_eq!((s.playlists, s.favorites, s.custom_eq, s.queue, s.folders), (1, 1, 1, 1, 1));
        assert_eq!(v["preferences"]["volume"], json!(0.4));
        assert_eq!(v["preferences"]["language"], json!("arabic"));
        assert!(v["preferences"].get("karaoke_python").is_none());
        assert!(!String::from_utf8_lossy(&bytes).contains("private/python"));
    }
    #[test]
    fn merge_adds_and_replace_swaps() {
        let backup = export(&sample(), "0.4.0");
        let mut other = json!({"volume": 0.9, "playlists": {"Mine": []}, "stations": {}, "tracks": [], "folders": ["D:/Songs"]});
        apply(&mut other, &backup, false, false);
        assert_eq!(other["playlists"].as_object().unwrap().len(), 2);
        assert_eq!(other["volume"], json!(0.9));
        assert_eq!(other["tracks"], json!([]));
        assert_eq!(other["folders"].as_array().unwrap().len(), 2);
        apply(&mut other, &backup, true, true);
        assert_eq!(other["playlists"].as_object().unwrap().len(), 1);
        assert_eq!(other["volume"], json!(0.4));
        assert_eq!(other["tracks"].as_array().unwrap().len(), 1);
    }
    #[test]
    fn rejects_other_files() {
        assert!(inspect(b"{}").is_err());
        assert!(inspect(b"not json").is_err());
        assert!(inspect(br#"{"format":"winamp-craft-backup","version":99}"#).is_err());
        assert!(inspect(br#"{"format":"winamp-craft-backup","version":1,"playlists":[]}"#).is_err());
    }
}
