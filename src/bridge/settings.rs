//! `Settings` QML singleton mirroring [`crate::config::Config`].

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("cxx-qt-lib/qstringlist.h");
        type QStringList = cxx_qt_lib::QStringList;
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qml_singleton]
        #[qproperty(i32, theme)]
        #[qproperty(QString, palette)]
        #[qproperty(f64, font_size)]
        #[qproperty(f64, zoom)]
        #[qproperty(QString, font_family)]
        #[qproperty(bool, readable_line_length)]
        #[qproperty(f64, line_width)]
        #[qproperty(f64, corner_radius)]
        #[qproperty(QString, quit_glow)]
        #[qproperty(bool, quit_cross)]
        #[qproperty(i32, default_view)]
        #[qproperty(bool, autosave)]
        #[qproperty(i32, autosave_delay_ms)]
        #[qproperty(bool, spellcheck)]
        #[qproperty(bool, auto_pair_brackets)]
        #[qproperty(bool, auto_pair_markdown)]
        #[qproperty(bool, smart_lists)]
        #[qproperty(bool, indent_tabs)]
        #[qproperty(i32, tab_size)]
        #[qproperty(i32, window_width)]
        #[qproperty(i32, window_height)]
        #[qproperty(QStringList, recent)]
        /// `palette/dark|light/element=#rrggbb`
        #[qproperty(QStringList, colors)]
        type Settings = super::SettingsRust;

        /// Write the current values to disk.
        #[qinvokable]
        fn save(self: &Settings);

        /// Restore defaults (keeps window geometry and recent files).
        #[qinvokable]
        fn reset(self: Pin<&mut Settings>);

        #[qinvokable]
        fn add_recent(self: Pin<&mut Settings>, path: &QString);

        #[qinvokable]
        fn config_path(self: &Settings) -> QString;
    }
}

use core::pin::Pin;
use cxx_qt::CxxQtType;
use cxx_qt_lib::{QString, QStringList};

use crate::config::{self, Config};

pub struct SettingsRust {
    theme: i32,
    palette: QString,
    font_size: f64,
    zoom: f64,
    font_family: QString,
    readable_line_length: bool,
    line_width: f64,
    corner_radius: f64,
    quit_glow: QString,
    quit_cross: bool,
    default_view: i32,
    autosave: bool,
    autosave_delay_ms: i32,
    spellcheck: bool,
    auto_pair_brackets: bool,
    auto_pair_markdown: bool,
    smart_lists: bool,
    indent_tabs: bool,
    tab_size: i32,
    window_width: i32,
    window_height: i32,
    recent: QStringList,
    colors: QStringList,
}

impl From<&Config> for SettingsRust {
    fn from(c: &Config) -> Self {
        let mut recent = QStringList::default();
        for r in &c.recent {
            recent.append(QString::from(r.as_str()));
        }
        let mut colors = QStringList::default();
        for (k, v) in &c.colors {
            colors.append(QString::from(format!("{k}={v}").as_str()));
        }
        Self {
            theme: c.theme,
            palette: QString::from(c.palette.as_str()),
            font_size: c.font_size,
            zoom: if c.zoom.is_finite() { c.zoom.clamp(0.5, 3.0) } else { 1.0 },
            font_family: QString::from(c.font_family.as_str()),
            readable_line_length: c.readable_line_length,
            line_width: c.line_width,
            corner_radius: c.corner_radius,
            quit_glow: QString::from(c.quit_glow.as_str()),
            quit_cross: c.quit_cross,
            default_view: c.default_view,
            autosave: c.autosave,
            autosave_delay_ms: c.autosave_delay_ms,
            spellcheck: c.spellcheck,
            auto_pair_brackets: c.auto_pair_brackets,
            auto_pair_markdown: c.auto_pair_markdown,
            smart_lists: c.smart_lists,
            indent_tabs: c.indent_tabs,
            tab_size: c.tab_size,
            window_width: c.window_width,
            window_height: c.window_height,
            recent,
            colors,
        }
    }
}

impl Default for SettingsRust {
    fn default() -> Self {
        Self::from(&config::load())
    }
}

impl SettingsRust {
    fn to_config(&self) -> Config {
        let recent = (0..self.recent.len()).filter_map(|i| self.recent.get(i)).map(|s| s.to_string()).collect();
        let colors = (0..self.colors.len())
            .filter_map(|i| self.colors.get(i))
            .filter_map(|s| s.to_string().split_once('=').map(|(k, v)| (k.to_string(), v.to_string())))
            .collect();
        Config {
            theme: self.theme,
            palette: self.palette.to_string(),
            font_size: self.font_size,
            zoom: self.zoom,
            font_family: self.font_family.to_string(),
            readable_line_length: self.readable_line_length,
            line_width: self.line_width,
            corner_radius: self.corner_radius,
            quit_glow: self.quit_glow.to_string(),
            quit_cross: self.quit_cross,
            default_view: self.default_view,
            autosave: self.autosave,
            autosave_delay_ms: self.autosave_delay_ms,
            spellcheck: self.spellcheck,
            auto_pair_brackets: self.auto_pair_brackets,
            auto_pair_markdown: self.auto_pair_markdown,
            smart_lists: self.smart_lists,
            indent_tabs: self.indent_tabs,
            tab_size: self.tab_size,
            window_width: self.window_width,
            window_height: self.window_height,
            recent,
            colors,
        }
    }
}

impl qobject::Settings {
    fn save(&self) {
        config::save(&self.rust().to_config());
    }

    fn reset(mut self: Pin<&mut Self>) {
        let d = Config::default();
        self.as_mut().set_theme(d.theme);
        self.as_mut().set_palette(QString::from(d.palette.as_str()));
        self.as_mut().set_colors(QStringList::default());
        self.as_mut().set_font_size(d.font_size);
        self.as_mut().set_font_family(QString::from(d.font_family.as_str()));
        self.as_mut().set_readable_line_length(d.readable_line_length);
        self.as_mut().set_line_width(d.line_width);
        self.as_mut().set_corner_radius(d.corner_radius);
        self.as_mut().set_quit_glow(QString::from(d.quit_glow.as_str()));
        self.as_mut().set_quit_cross(d.quit_cross);
        self.as_mut().set_default_view(d.default_view);
        self.as_mut().set_autosave(d.autosave);
        self.as_mut().set_autosave_delay_ms(d.autosave_delay_ms);
        self.as_mut().set_spellcheck(d.spellcheck);
        self.as_mut().set_auto_pair_brackets(d.auto_pair_brackets);
        self.as_mut().set_auto_pair_markdown(d.auto_pair_markdown);
        self.as_mut().set_smart_lists(d.smart_lists);
        self.as_mut().set_indent_tabs(d.indent_tabs);
        self.as_mut().set_tab_size(d.tab_size);
        self.save();
    }

    fn add_recent(mut self: Pin<&mut Self>, path: &QString) {
        let p = path.to_string();
        if p.is_empty() {
            return;
        }
        let mut list: Vec<String> = self.rust().to_config().recent;
        list.retain(|r| r != &p);
        list.insert(0, p);
        list.truncate(12);
        let mut q = QStringList::default();
        for r in &list {
            q.append(QString::from(r.as_str()));
        }
        self.as_mut().set_recent(q);
        self.save();
    }

    fn config_path(&self) -> QString {
        QString::from(config::path().to_string_lossy().as_ref())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quit_button_survives_a_round_trip_and_old_configs_get_plain_amber() {
        let old: Config = toml::from_str("corner_radius = 8.0").unwrap();
        assert_eq!((old.quit_glow.as_str(), old.quit_cross), ("amber", false));
        let cfg = Config { quit_glow: "#12ab9f".into(), quit_cross: true, ..old };
        let back = SettingsRust::from(&cfg).to_config();
        assert_eq!(toml::to_string(&back).unwrap(), toml::to_string(&cfg).unwrap());
    }
}
