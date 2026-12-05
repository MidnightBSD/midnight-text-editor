use crate::encoding::TextEncoding;
use anyhow::Result;
use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

pub const MIN_FONT_SIZE: f64 = 6.0;
pub const MAX_FONT_SIZE: f64 = 72.0;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Preferences {
    pub font_family: String,
    pub font_size: f64,
    pub default_encoding: TextEncoding,
    pub color_scheme: String,
    pub show_line_numbers: bool,
    pub highlight_current_line: bool,
    pub word_wrap: bool,
    pub tab_width: u32,
    pub insert_spaces: bool,
    pub restore_tabs_on_startup: bool,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            font_family: "Monospace".to_string(),
            font_size: 11.0,
            default_encoding: TextEncoding::Utf8,
            color_scheme: "Adwaita".to_string(),
            show_line_numbers: true,
            highlight_current_line: true,
            word_wrap: false,
            tab_width: 4,
            insert_spaces: true,
            restore_tabs_on_startup: true,
        }
    }
}

impl Preferences {
    pub fn clamp(&mut self) {
        if !self.font_size.is_finite() {
            self.font_size = 11.0;
        }
        self.font_size = self.font_size.clamp(MIN_FONT_SIZE, MAX_FONT_SIZE);
        self.tab_width = self.tab_width.clamp(1, 16);
        if self.font_family.trim().is_empty() {
            self.font_family = "Monospace".to_string();
        }
    }

    pub fn config_path() -> PathBuf {
        config_dir().join("preferences.json")
    }

    pub fn load() -> Self {
        Self::load_from(&Self::config_path())
    }

    pub fn load_from(path: &Path) -> Self {
        let Ok(contents) = fs::read_to_string(path) else {
            return Self::default();
        };
        let mut prefs: Self = serde_json::from_str(&contents).unwrap_or_default();
        prefs.clamp();
        prefs
    }

    pub fn save(&self) -> Result<()> {
        self.save_to(&Self::config_path())
    }

    pub fn save_to(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut normalized = self.clone();
        normalized.clamp();
        let json = serde_json::to_string_pretty(&normalized)?;
        fs::write(path, json)?;
        Ok(())
    }

    /// Generate GTK4 CSS applying the configured font family and size to editor text views.
    pub fn editor_css(&self) -> String {
        let escaped_family = self.font_family.replace('\\', "\\\\").replace('"', "\\\"");
        let size = self.font_size.clamp(MIN_FONT_SIZE, MAX_FONT_SIZE);
        format!(
            "textview.editor-view {{\n    font-family: \"{}\";\n    font-size: {:.1}pt;\n}}\n\
             label.font-preview {{\n    font-family: \"{}\";\n    font-size: {:.1}pt;\n}}\n",
            escaped_family, size, escaped_family, size
        )
    }
}

pub fn config_dir() -> PathBuf {
    if let Some(proj) = ProjectDirs::from("org", "midnight", "midnight-text-editor") {
        return proj.config_dir().to_path_buf();
    }
    if let Ok(home) = std::env::var("HOME") {
        return PathBuf::from(home)
            .join(".config")
            .join("midnight-text-editor");
    }
    PathBuf::from(".midnight-text-editor-config")
}

pub fn data_dir() -> PathBuf {
    if let Some(proj) = ProjectDirs::from("org", "midnight", "midnight-text-editor") {
        return proj.data_local_dir().to_path_buf();
    }
    if let Ok(home) = std::env::var("HOME") {
        return PathBuf::from(home)
            .join(".local")
            .join("share")
            .join("midnight-text-editor");
    }
    PathBuf::from(".midnight-text-editor-data")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preferences_roundtrip_and_css() {
        let dir = std::env::temp_dir().join("midnight-text-editor-test-prefs");
        let _ = fs::remove_dir_all(&dir);
        let path = dir.join("preferences.json");

        let prefs = Preferences {
            font_family: "DejaVu Sans Mono".to_string(),
            font_size: 14.5,
            default_encoding: TextEncoding::Utf8,
            color_scheme: "Adwaita-dark".to_string(),
            ..Default::default()
        };
        prefs.save_to(&path).unwrap();

        let loaded = Preferences::load_from(&path);
        assert_eq!(loaded, prefs);

        let css = loaded.editor_css();
        assert!(css.contains("\"DejaVu Sans Mono\""));
        assert!(css.contains("14.5pt"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn font_size_is_clamped() {
        let mut prefs = Preferences {
            font_size: 200.0,
            ..Default::default()
        };
        prefs.clamp();
        assert_eq!(prefs.font_size, MAX_FONT_SIZE);

        prefs.font_size = 1.0;
        prefs.clamp();
        assert_eq!(prefs.font_size, MIN_FONT_SIZE);
    }
}
