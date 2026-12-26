//! Persistent settings (~/.config/varbdawn/config.toml).

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// 0 = follow system, 1 = light, 2 = dark.
    pub theme: i32,
    /// Colour theme: a key of `presets` in qml/Theme.qml.
    pub palette: String,
    pub font_size: f64,
    /// Zoom of the last used window (1 = 100 %).
    pub zoom: f64,
    /// Empty = system default sans-serif.
    pub font_family: String,
    pub readable_line_length: bool,
    pub line_width: f64,
    pub corner_radius: f64,
    /// Colour of the quit button's light: a key of `tones` in qml/QuitGlow.qml,
    /// "accent" (the colour theme's) or `#rrggbb`.
    pub quit_glow: String,
    /// Draw a × in the light.
    pub quit_cross: bool,
    /// 0 = Live Preview, 1 = Source, 2 = Reading.
    pub default_view: i32,
    pub autosave: bool,
    pub autosave_delay_ms: i32,
    pub spellcheck: bool,
    pub auto_pair_brackets: bool,
    pub auto_pair_markdown: bool,
    pub smart_lists: bool,
    pub indent_tabs: bool,
    pub tab_size: i32,
    pub window_width: i32,
    pub window_height: i32,
    pub recent: Vec<String>,
    /// Colours changed by the user: `palette/dark|light/element` = `#rrggbb`.
    pub colors: BTreeMap<String, String>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            theme: 0,
            palette: "obsidian".into(),
            font_size: 16.0,
            zoom: 1.0,
            font_family: String::new(),
            readable_line_length: true,
            line_width: 700.0,
            corner_radius: 12.0,
            quit_glow: "amber".into(),
            quit_cross: false,
            default_view: 0,
            autosave: true,
            autosave_delay_ms: 1000,
            spellcheck: false,
            auto_pair_brackets: true,
            auto_pair_markdown: true,
            smart_lists: true,
            indent_tabs: true,
            tab_size: 4,
            window_width: 860,
            window_height: 960,
            recent: Vec::new(),
            colors: BTreeMap::new(),
        }
    }
}

pub fn path() -> PathBuf {
    dirs::config_dir().unwrap_or_else(|| PathBuf::from(".")).join("varbdawn").join("config.toml")
}

pub fn load() -> Config {
    std::fs::read_to_string(path()).ok().and_then(|s| toml::from_str(&s).ok()).unwrap_or_default()
}

pub fn save(cfg: &Config) {
    let p = path();
    if let Some(dir) = p.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(s) = toml::to_string_pretty(cfg) {
        let tmp = p.with_extension("toml.tmp");
        if std::fs::write(&tmp, s).is_ok() {
            let _ = std::fs::rename(tmp, p);
        }
    }
}
