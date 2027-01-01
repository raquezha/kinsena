//! Local appearance preference persistence (theme mode and palette ID).

use crate::{ThemePref, palettes};
use std::path::PathBuf;

pub(crate) fn appearance_prefs_path() -> Option<PathBuf> {
    if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME")
        && !xdg.trim().is_empty()
    {
        return Some(PathBuf::from(xdg).join("kinsena").join("appearance.json"));
    }
    if let Ok(appdata) = std::env::var("APPDATA")
        && !appdata.trim().is_empty()
    {
        return Some(PathBuf::from(appdata).join("kinsena").join("appearance.json"));
    }
    std::env::var("HOME")
        .ok()
        .filter(|h| !h.trim().is_empty())
        .map(|h| PathBuf::from(h).join(".config").join("kinsena").join("appearance.json"))
}

pub(crate) fn encode_appearance_prefs(theme_pref: ThemePref, palette_id: &str) -> String {
    let theme = match theme_pref {
        ThemePref::System => "system",
        ThemePref::Light => "light",
        ThemePref::Dark => "dark",
    };
    serde_json::json!({
        "theme": theme,
        "palette": palette_id,
    })
    .to_string()
}

pub(crate) fn parse_appearance_json(
    raw: &str,
) -> Option<(Option<ThemePref>, Option<String>)> {
    let val = serde_json::from_str::<serde_json::Value>(raw).ok()?;
    let theme = val.get("theme").and_then(|v| v.as_str()).and_then(|t| match t {
        "light" => Some(ThemePref::Light),
        "dark" => Some(ThemePref::Dark),
        "system" => Some(ThemePref::System),
        _ => None,
    });
    let palette = val
        .get("palette")
        .and_then(|v| v.as_str())
        .map(|p| palettes::palette_by_id(p).id.to_string());
    Some((theme, palette))
}

pub(crate) fn save_appearance_prefs(theme_pref: ThemePref, palette_id: &str) {
    if cfg!(test) || std::env::args().any(|a| a == "--scene" || a == "--snap") {
        return;
    }
    let Some(path) = appearance_prefs_path() else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = std::fs::write(path, encode_appearance_prefs(theme_pref, palette_id));
}

pub(crate) fn read_appearance_prefs() -> Option<String> {
    if cfg!(test) || std::env::args().any(|a| a == "--scene" || a == "--snap") {
        return None;
    }
    let path = appearance_prefs_path()?;
    std::fs::read_to_string(path).ok()
}
