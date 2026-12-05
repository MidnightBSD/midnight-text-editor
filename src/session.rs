use crate::encoding::{LineEnding, TextEncoding};
use crate::preferences::data_dir;
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct TabSnapshot {
    pub path: Option<PathBuf>,
    pub title: String,
    pub encoding: TextEncoding,
    pub line_ending: LineEnding,
    pub language_id: Option<String>,
    pub language_manual: bool,
    pub cursor_line: i32,
    pub cursor_column: i32,
    pub modified: bool,
    pub draft_id: Option<String>,
}

impl Default for TabSnapshot {
    fn default() -> Self {
        Self {
            path: None,
            title: "Untitled 1".to_string(),
            encoding: TextEncoding::Utf8,
            line_ending: LineEnding::Lf,
            language_id: None,
            language_manual: false,
            cursor_line: 1,
            cursor_column: 1,
            modified: false,
            draft_id: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct SessionState {
    pub window_width: i32,
    pub window_height: i32,
    pub active_tab: usize,
    pub tabs: Vec<TabSnapshot>,
}

impl Default for SessionState {
    fn default() -> Self {
        Self {
            window_width: 1120,
            window_height: 760,
            active_tab: 0,
            tabs: Vec::new(),
        }
    }
}

/// Manages session JSON and unsaved draft buffers so all open tabs restore seamlessly.
#[derive(Debug, Clone)]
pub struct SessionStore {
    base_dir: PathBuf,
}

impl Default for SessionStore {
    fn default() -> Self {
        Self {
            base_dir: data_dir(),
        }
    }
}

impl SessionStore {
    #[allow(dead_code)]
    pub fn with_dir(base_dir: PathBuf) -> Self {
        Self { base_dir }
    }

    pub fn session_path(&self) -> PathBuf {
        self.base_dir.join("session.json")
    }

    pub fn drafts_dir(&self) -> PathBuf {
        self.base_dir.join("drafts")
    }

    pub fn draft_path(&self, draft_id: &str) -> PathBuf {
        self.drafts_dir().join(format!("{draft_id}.txt"))
    }

    pub fn load(&self) -> SessionState {
        let Ok(contents) = fs::read_to_string(self.session_path()) else {
            return SessionState::default();
        };
        serde_json::from_str(&contents).unwrap_or_default()
    }

    pub fn read_draft(&self, draft_id: &str) -> Option<String> {
        fs::read_to_string(self.draft_path(draft_id)).ok()
    }

    /// Save session metadata and write out drafts for any unsaved/modified tabs.
    /// `drafts` is a list of `(draft_id, text)` pairs referenced by `state.tabs`.
    pub fn save(&self, state: &SessionState, drafts: &[(String, String)]) -> Result<()> {
        fs::create_dir_all(&self.base_dir)?;
        let drafts_dir = self.drafts_dir();
        fs::create_dir_all(&drafts_dir)?;

        let mut active_ids = HashSet::new();
        for (draft_id, text) in drafts {
            active_ids.insert(format!("{draft_id}.txt"));
            fs::write(self.draft_path(draft_id), text)?;
        }

        // Remove stale draft files no longer referenced by the session
        if let Ok(entries) = fs::read_dir(&drafts_dir) {
            for entry in entries.flatten() {
                if let Some(name) = entry.file_name().to_str()
                    && !active_ids.contains(name)
                {
                    let _ = fs::remove_file(entry.path());
                }
            }
        }

        let json = serde_json::to_string_pretty(state)?;
        let tmp_path = self.base_dir.join("session.json.tmp");
        fs::write(&tmp_path, json)?;
        fs::rename(&tmp_path, self.session_path())?;
        Ok(())
    }

    #[allow(dead_code)]
    pub fn base_dir(&self) -> &Path {
        &self.base_dir
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_and_drafts_roundtrip_and_cleanup() {
        let dir = std::env::temp_dir().join("midnight-text-editor-test-session");
        let _ = fs::remove_dir_all(&dir);
        let store = SessionStore::with_dir(dir.clone());

        let state = SessionState {
            window_width: 1200,
            window_height: 800,
            active_tab: 1,
            tabs: vec![
                TabSnapshot {
                    path: Some(PathBuf::from("/tmp/example.rs")),
                    title: "example.rs".to_string(),
                    encoding: TextEncoding::Utf8,
                    line_ending: LineEnding::Lf,
                    language_id: Some("rust".to_string()),
                    language_manual: false,
                    cursor_line: 12,
                    cursor_column: 5,
                    modified: false,
                    draft_id: None,
                },
                TabSnapshot {
                    path: None,
                    title: "Untitled 1".to_string(),
                    encoding: TextEncoding::Utf16Le,
                    line_ending: LineEnding::CrLf,
                    language_id: Some("python".to_string()),
                    language_manual: true,
                    cursor_line: 3,
                    cursor_column: 1,
                    modified: true,
                    draft_id: Some("tab-1".to_string()),
                },
            ],
        };

        store
            .save(&state, &[("tab-1".to_string(), "print('hi')".to_string())])
            .unwrap();

        let loaded = store.load();
        assert_eq!(loaded, state);
        assert_eq!(store.read_draft("tab-1").as_deref(), Some("print('hi')"));

        // Saving a new session without tab-1 cleans up the stale draft
        let state2 = SessionState {
            tabs: vec![],
            ..Default::default()
        };
        store.save(&state2, &[]).unwrap();
        assert!(store.read_draft("tab-1").is_none());

        let _ = fs::remove_dir_all(&dir);
    }
}
