use crate::encoding::{LineEnding, TextEncoding, decode_auto, decode_with, encode_with};
use crate::preferences::Preferences;
use crate::session::TabSnapshot;
use anyhow::{Context, Result, bail};
use gtk4::prelude::*;
use sourceview5::prelude::*;
use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// Curated list of common language IDs in GtkSourceView 5 (shown first in the language picker).
pub const COMMON_LANGUAGE_IDS: &[&str] = &[
    "rust",
    "c",
    "cpp",
    "python3",
    "python",
    "js",
    "typescript",
    "html",
    "css",
    "json",
    "toml",
    "yaml",
    "markdown",
    "sh",
    "sql",
    "go",
    "java",
    "xml",
    "ruby",
    "php",
    "lua",
    "makefile",
    "dockerfile",
    "diff",
    "ini",
];

#[derive(Debug, Clone)]
pub struct LanguageInfo {
    pub id: String,
    pub name: String,
    pub section: String,
}

/// Returns all installed GtkSourceView 5 languages sorted by name.
pub fn available_languages() -> Vec<LanguageInfo> {
    let lm = sourceview5::LanguageManager::default();
    let mut list = Vec::new();
    for id in lm.language_ids() {
        if let Some(lang) = lm.language(&id) {
            if lang.is_hidden() {
                continue;
            }
            list.push(LanguageInfo {
                id: id.to_string(),
                name: lang.name().to_string(),
                section: lang.section().to_string(),
            });
        }
    }
    list.sort_by_key(|a| a.name.to_lowercase());
    list
}

/// Returns all available GtkSourceView 5 style scheme IDs and display names.
pub fn available_style_schemes() -> Vec<(String, String)> {
    let sm = sourceview5::StyleSchemeManager::default();
    let mut schemes = Vec::new();
    for id in sm.scheme_ids() {
        if let Some(scheme) = sm.scheme(&id) {
            schemes.push((id.to_string(), scheme.name().to_string()));
        }
    }
    schemes.sort_by_key(|a| a.1.to_lowercase());
    schemes
}

/// Detect the GtkSourceView language for a file path.
pub fn detect_language(path: &Path) -> Option<sourceview5::Language> {
    let lm = sourceview5::LanguageManager::default();

    // Try GtkSourceView's built-in filename + MIME matching first
    if let Some(lang) = lm.guess_language(Some(path), None) {
        return Some(lang);
    }

    // Fallback by filename / extension for common languages
    if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
        let lower = name.to_ascii_lowercase();
        let fallback_id = match lower.as_str() {
            "makefile" | "gnumakefile" => Some("makefile"),
            "dockerfile" => Some("dockerfile"),
            "cmakelists.txt" => Some("cmake"),
            "cargo.lock" => Some("toml"),
            _ => None,
        };
        if let Some(id) = fallback_id
            && let Some(lang) = lm.language(id)
        {
            return Some(lang);
        }
    }

    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())?;

    let candidates: &[&str] = match ext.as_str() {
        "rs" => &["rust"],
        "c" | "h" => &["c"],
        "cpp" | "cc" | "cxx" | "hpp" | "hh" | "hxx" => &["cpp"],
        "py" | "pyw" | "pyi" => &["python3", "python"],
        "js" | "mjs" | "cjs" | "jsx" => &["js"],
        "ts" | "mts" | "cts" | "tsx" => &["typescript-jsx", "typescript", "js"],
        "html" | "htm" => &["html"],
        "css" => &["css"],
        "scss" => &["scss", "css"],
        "json" | "jsonc" => &["json"],
        "toml" => &["toml", "ini"],
        "yaml" | "yml" => &["yaml"],
        "md" | "markdown" => &["markdown"],
        "sh" | "bash" | "zsh" | "ksh" => &["sh"],
        "sql" => &["sql"],
        "go" => &["go"],
        "java" => &["java"],
        "xml" | "svg" | "ui" | "glade" => &["xml"],
        "rb" => &["ruby"],
        "php" => &["php"],
        "lua" => &["lua"],
        "diff" | "patch" => &["diff"],
        "ini" | "cfg" | "conf" => &["ini"],
        "cmake" => &["cmake"],
        _ => &[],
    };

    for id in candidates {
        if let Some(lang) = lm.language(id) {
            return Some(lang);
        }
    }
    None
}

#[derive(Debug, Clone)]
pub struct DocumentMeta {
    pub path: Option<PathBuf>,
    pub untitled_name: String,
    pub encoding: TextEncoding,
    pub line_ending: LineEnding,
    pub language_id: Option<String>,
    pub language_manual: bool,
    pub modified: bool,
    pub suppress_modified: bool,
}

#[derive(Clone)]
pub struct DocumentTab {
    pub id: u64,
    pub scrolled_window: gtk4::ScrolledWindow,
    pub view: sourceview5::View,
    pub buffer: sourceview5::Buffer,
    pub search_settings: sourceview5::SearchSettings,
    pub search_context: sourceview5::SearchContext,
    pub tab_box: gtk4::Box,
    pub tab_label: gtk4::Label,
    pub close_button: gtk4::Button,
    pub meta: Rc<RefCell<DocumentMeta>>,
}

impl DocumentTab {
    pub fn new_empty(id: u64, untitled_name: String, prefs: &Preferences) -> Self {
        let buffer = sourceview5::Buffer::new(None);
        buffer.set_highlight_syntax(true);
        buffer.set_highlight_matching_brackets(true);

        let view = sourceview5::View::with_buffer(&buffer);
        view.add_css_class("editor-view");
        view.set_auto_indent(true);
        view.set_smart_backspace(true);
        view.set_smart_home_end(sourceview5::SmartHomeEndType::Before);
        view.set_top_margin(6);
        view.set_bottom_margin(6);
        view.set_left_margin(6);
        view.set_right_margin(8);
        view.set_hexpand(true);
        view.set_vexpand(true);

        let scrolled_window = gtk4::ScrolledWindow::builder()
            .hexpand(true)
            .vexpand(true)
            .child(&view)
            .build();

        let search_settings = sourceview5::SearchSettings::new();
        search_settings.set_wrap_around(true);
        let search_context = sourceview5::SearchContext::new(&buffer, Some(&search_settings));
        search_context.set_highlight(true);

        let tab_label = gtk4::Label::new(Some(&untitled_name));
        tab_label.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        tab_label.set_max_width_chars(24);

        let close_button = gtk4::Button::from_icon_name("window-close-symbolic");
        close_button.add_css_class("flat");
        close_button.add_css_class("tab-close-btn");
        close_button.set_tooltip_text(Some("Close tab (Ctrl+W)"));
        close_button.set_focusable(false);

        let tab_box = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
        tab_box.append(&tab_label);
        tab_box.append(&close_button);

        let meta = Rc::new(RefCell::new(DocumentMeta {
            path: None,
            untitled_name,
            encoding: prefs.default_encoding,
            line_ending: LineEnding::Lf,
            language_id: None,
            language_manual: false,
            modified: false,
            suppress_modified: false,
        }));

        let tab = Self {
            id,
            scrolled_window,
            view,
            buffer,
            search_settings,
            search_context,
            tab_box,
            tab_label,
            close_button,
            meta,
        };

        tab.apply_preferences(prefs);
        tab.update_tab_header();
        tab
    }

    pub fn load_file(
        &self,
        path: &Path,
        explicit_encoding: Option<TextEncoding>,
        default_encoding: TextEncoding,
    ) -> Result<bool> {
        let bytes =
            fs::read(path).with_context(|| format!("Failed to read file '{}'", path.display()))?;
        let decoded = match explicit_encoding {
            Some(enc) => decode_with(&bytes, enc),
            None => decode_auto(&bytes, default_encoding),
        };

        self.set_text_without_marking_modified(&decoded.text);

        {
            let mut meta = self.meta.borrow_mut();
            meta.path = Some(path.to_path_buf());
            meta.encoding = decoded.encoding;
            meta.line_ending = decoded.line_ending;
            meta.modified = false;
        }

        let is_manual = self.meta.borrow().language_manual;
        if !is_manual {
            if let Some(lang) = detect_language(path) {
                self.set_language(Some(lang.id().as_str()), false);
            } else {
                self.set_language(None, false);
            }
        }

        self.set_cursor_position(1, 1);
        self.update_tab_header();
        Ok(decoded.had_errors)
    }

    pub fn load_from_snapshot(
        &self,
        snap: &TabSnapshot,
        draft_text: Option<String>,
        default_encoding: TextEncoding,
    ) -> Result<()> {
        if let Some(text) = draft_text {
            self.set_text_without_marking_modified(&text);
            {
                let mut meta = self.meta.borrow_mut();
                meta.path = snap.path.clone();
                meta.untitled_name = snap.title.clone();
                meta.encoding = snap.encoding;
                meta.line_ending = snap.line_ending;
                meta.modified = snap.modified;
            }
            if snap.language_manual {
                self.set_language(snap.language_id.as_deref(), true);
            } else if let Some(ref lang_id) = snap.language_id {
                self.set_language(Some(lang_id), false);
            } else if let Some(ref p) = snap.path
                && let Some(lang) = detect_language(p)
            {
                self.set_language(Some(lang.id().as_str()), false);
            }
            self.set_cursor_position(snap.cursor_line, snap.cursor_column);
            self.update_tab_header();
            return Ok(());
        }

        if let Some(ref path) = snap.path
            && path.exists()
        {
            let _ = self.load_file(path, Some(snap.encoding), default_encoding)?;
            if snap.language_manual {
                self.set_language(snap.language_id.as_deref(), true);
            }
            self.set_cursor_position(snap.cursor_line, snap.cursor_column);
            self.update_tab_header();
            return Ok(());
        }

        // File missing and no draft: restore empty placeholder with saved metadata
        {
            let mut meta = self.meta.borrow_mut();
            meta.path = snap.path.clone();
            meta.untitled_name = snap.title.clone();
            meta.encoding = snap.encoding;
            meta.line_ending = snap.line_ending;
            meta.modified = false;
        }
        if let Some(ref lang_id) = snap.language_id {
            self.set_language(Some(lang_id), snap.language_manual);
        }
        self.update_tab_header();
        Ok(())
    }

    pub fn reopen_with_encoding(&self, encoding: TextEncoding) -> Result<bool> {
        if self.is_modified() {
            bail!("Save your changes before reopening with another encoding.");
        }

        let path = self
            .meta
            .borrow()
            .path
            .clone()
            .context("Cannot reopen an unsaved document with another encoding")?;
        self.load_file(&path, Some(encoding), encoding)
    }

    pub fn save_to_path(&self, path: &Path) -> Result<()> {
        let text = self.text();
        let (encoding, line_ending) = {
            let meta = self.meta.borrow();
            (meta.encoding, meta.line_ending)
        };
        let encoded = encode_with(&text, encoding, line_ending);
        if encoded.had_unmappable {
            bail!(
                "{} cannot represent some characters in this document. Choose UTF-8 or another compatible encoding and try again.",
                encoding.display_name()
            );
        }

        fs::write(path, &encoded.bytes)
            .with_context(|| format!("Failed to write file '{}'", path.display()))?;

        let should_detect_lang = {
            let mut meta = self.meta.borrow_mut();
            let path_changed = meta.path.as_deref() != Some(path);
            meta.path = Some(path.to_path_buf());
            meta.modified = false;
            path_changed && !meta.language_manual
        };

        if should_detect_lang && let Some(lang) = detect_language(path) {
            self.set_language(Some(lang.id().as_str()), false);
        }

        self.update_tab_header();
        Ok(())
    }

    pub fn set_text_without_marking_modified(&self, text: &str) {
        self.meta.borrow_mut().suppress_modified = true;
        self.buffer.begin_irreversible_action();
        self.buffer.set_text(text);
        self.buffer.end_irreversible_action();
        self.meta.borrow_mut().suppress_modified = false;
    }

    pub fn text(&self) -> String {
        let start = self.buffer.start_iter();
        let end = self.buffer.end_iter();
        self.buffer.text(&start, &end, true).to_string()
    }

    pub fn apply_preferences(&self, prefs: &Preferences) {
        self.view.set_show_line_numbers(prefs.show_line_numbers);
        self.view
            .set_highlight_current_line(prefs.highlight_current_line);
        self.view.set_tab_width(prefs.tab_width);
        self.view
            .set_insert_spaces_instead_of_tabs(prefs.insert_spaces);
        self.view.set_wrap_mode(if prefs.word_wrap {
            gtk4::WrapMode::WordChar
        } else {
            gtk4::WrapMode::None
        });

        let sm = sourceview5::StyleSchemeManager::default();
        if let Some(scheme) = sm.scheme(&prefs.color_scheme) {
            self.buffer.set_style_scheme(Some(&scheme));
        } else if let Some(fallback) = sm.scheme("Adwaita") {
            self.buffer.set_style_scheme(Some(&fallback));
        }
    }

    pub fn set_language(&self, lang_id: Option<&str>, manual: bool) {
        let lm = sourceview5::LanguageManager::default();
        let lang = lang_id.and_then(|id| lm.language(id));
        self.buffer.set_language(lang.as_ref());
        let mut meta = self.meta.borrow_mut();
        meta.language_id = lang.map(|l| l.id().to_string());
        meta.language_manual = manual;
    }

    pub fn language_display_name(&self) -> String {
        if let Some(lang) = self.buffer.language() {
            lang.name().to_string()
        } else {
            "Plain Text".to_string()
        }
    }

    pub fn set_encoding(&self, encoding: TextEncoding) {
        let changed = {
            let mut meta = self.meta.borrow_mut();
            if meta.encoding != encoding {
                meta.encoding = encoding;
                if meta.path.is_some() {
                    meta.modified = true;
                }
                true
            } else {
                false
            }
        };
        if changed {
            self.update_tab_header();
        }
    }

    pub fn set_line_ending(&self, line_ending: LineEnding) {
        let changed = {
            let mut meta = self.meta.borrow_mut();
            if meta.line_ending != line_ending {
                meta.line_ending = line_ending;
                if meta.path.is_some() {
                    meta.modified = true;
                }
                true
            } else {
                false
            }
        };
        if changed {
            self.update_tab_header();
        }
    }

    pub fn mark_modified(&self, modified: bool) {
        {
            let mut meta = self.meta.borrow_mut();
            if meta.suppress_modified {
                return;
            }
            if meta.modified == modified {
                return;
            }
            meta.modified = modified;
        }
        self.update_tab_header();
    }

    pub fn is_modified(&self) -> bool {
        self.meta.borrow().modified
    }

    pub fn path(&self) -> Option<PathBuf> {
        self.meta.borrow().path.clone()
    }

    pub fn encoding(&self) -> TextEncoding {
        self.meta.borrow().encoding
    }

    pub fn line_ending(&self) -> LineEnding {
        self.meta.borrow().line_ending
    }

    pub fn base_title(&self) -> String {
        let meta = self.meta.borrow();
        if let Some(ref p) = meta.path {
            p.file_name()
                .and_then(|n| n.to_str())
                .map(|s| s.to_string())
                .unwrap_or_else(|| p.display().to_string())
        } else {
            meta.untitled_name.clone()
        }
    }

    pub fn display_title(&self) -> String {
        let base = self.base_title();
        if self.is_modified() {
            format!("• {base}")
        } else {
            base
        }
    }

    pub fn update_tab_header(&self) {
        self.tab_label.set_text(&self.display_title());
        let meta = self.meta.borrow();
        let tooltip = match &meta.path {
            Some(p) => format!("{} ({})", p.display(), meta.encoding.short_label()),
            None => format!("{} ({})", meta.untitled_name, meta.encoding.short_label()),
        };
        self.tab_box.set_tooltip_text(Some(&tooltip));
    }

    /// Returns 1-based `(line, column, selected_chars)`.
    pub fn cursor_info(&self) -> (i32, i32, usize) {
        let insert_mark = self.buffer.get_insert();
        let iter = self.buffer.iter_at_mark(&insert_mark);
        let line = iter.line() + 1;
        let col = iter.line_offset() + 1;
        let sel = if let Some((s, e)) = self.buffer.selection_bounds() {
            (e.offset() - s.offset()).unsigned_abs() as usize
        } else {
            0
        };
        (line, col, sel)
    }

    pub fn set_cursor_position(&self, line_1based: i32, col_1based: i32) {
        let target_line = (line_1based - 1).max(0);
        let max_line = (self.buffer.line_count() - 1).max(0);
        let line = target_line.min(max_line);
        if let Some(mut iter) = self.buffer.iter_at_line(line) {
            let max_col = (iter.chars_in_line() - if iter.ends_line() { 0 } else { 1 }).max(0);
            let col = (col_1based - 1).max(0).min(max_col);
            iter.set_line_offset(col);
            self.buffer.place_cursor(&iter);
            self.view
                .scroll_to_mark(&self.buffer.get_insert(), 0.15, false, 0.0, 0.0);
        }
    }

    pub fn copy_selection(&self) {
        let clipboard = self.view.clipboard();
        self.buffer.copy_clipboard(&clipboard);
    }

    pub fn cut_selection(&self) {
        let clipboard = self.view.clipboard();
        self.buffer
            .cut_clipboard(&clipboard, self.view.is_editable());
    }

    pub fn paste_clipboard(&self) {
        let clipboard = self.view.clipboard();
        self.buffer
            .paste_clipboard(&clipboard, None, self.view.is_editable());
    }

    pub fn undo(&self) {
        if self.buffer.can_undo() {
            self.buffer.undo();
        }
    }

    pub fn redo(&self) {
        if self.buffer.can_redo() {
            self.buffer.redo();
        }
    }

    /// Build a session snapshot and optional draft text if the tab has unsaved edits.
    pub fn snapshot(&self, slot_index: usize) -> (TabSnapshot, Option<(String, String)>) {
        let (line, col, _) = self.cursor_info();
        let meta = self.meta.borrow();
        let text = self.text();
        let needs_draft = meta.modified || (meta.path.is_none() && !text.is_empty());
        let (draft_id, draft_pair) = if needs_draft {
            let id = format!("draft-{slot_index}");
            (Some(id.clone()), Some((id, text)))
        } else {
            (None, None)
        };

        let snap = TabSnapshot {
            path: meta.path.clone(),
            title: if meta.path.is_some() {
                self.base_title()
            } else {
                meta.untitled_name.clone()
            },
            encoding: meta.encoding,
            line_ending: meta.line_ending,
            language_id: meta.language_id.clone(),
            language_manual: meta.language_manual,
            cursor_line: line,
            cursor_column: col,
            modified: meta.modified,
            draft_id,
        };
        (snap, draft_pair)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires a GTK display"]
    fn encoding_actions_preserve_unsaved_edits() {
        gtk4::init().expect("GTK display required for this test");

        struct TestDir(PathBuf);
        impl Drop for TestDir {
            fn drop(&mut self) {
                let _ = fs::remove_dir_all(&self.0);
            }
        }

        let path = std::env::temp_dir().join(format!(
            "midnight-text-editor-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
        ));
        fs::create_dir(&path).unwrap();
        let dir = TestDir(path);
        let original = dir.0.join("original.txt");
        let copy = dir.0.join("copy.txt");
        let new = dir.0.join("new.txt");
        fs::write(&original, b"original").unwrap();
        fs::write(&copy, b"do not overwrite").unwrap();

        let tab = DocumentTab::new_empty(1, "Untitled".into(), &Preferences::default());
        tab.load_file(&original, Some(TextEncoding::Utf8), TextEncoding::Utf8)
            .unwrap();
        let edits = "original: 你";
        tab.set_text_without_marking_modified(edits);
        tab.mark_modified(true);
        tab.set_encoding(TextEncoding::Iso8859_1);

        for destination in [&original, &copy, &new] {
            let err = tab.save_to_path(destination).unwrap_err();
            assert!(err.to_string().contains("Choose UTF-8"));
        }
        assert_eq!(fs::read(&original).unwrap(), b"original");
        assert_eq!(fs::read(&copy).unwrap(), b"do not overwrite");
        assert!(!new.exists());

        tab.reopen_with_encoding(TextEncoding::Utf8).unwrap_err();
        assert_eq!(tab.text(), edits);
        assert_eq!(tab.path().as_deref(), Some(original.as_path()));
        assert_eq!(tab.encoding(), TextEncoding::Iso8859_1);
        assert!(tab.is_modified());
        let (snapshot, draft) = tab.snapshot(0);
        assert!(snapshot.modified);
        assert_eq!(draft.unwrap().1, edits);

        tab.set_encoding(TextEncoding::Utf8);
        tab.save_to_path(&original).unwrap();
        assert_eq!(fs::read(&original).unwrap(), edits.as_bytes());
        assert!(!tab.is_modified());
        assert!(tab.snapshot(0).1.is_none());

        fs::write(&original, [0xe9]).unwrap();
        assert!(!tab.reopen_with_encoding(TextEncoding::Iso8859_1).unwrap());
        assert_eq!(tab.text(), "é");
        assert!(!tab.is_modified());
    }

    #[test]
    fn detects_common_programming_languages_and_schemes() {
        if gtk4::init().is_err() {
            // Skip GUI-dependent language manager check in headless environments
            return;
        }

        let langs = available_languages();
        assert!(
            !langs.is_empty(),
            "expected GtkSourceView languages to be available"
        );

        let schemes = available_style_schemes();
        assert!(
            !schemes.is_empty(),
            "expected GtkSourceView style schemes to be available"
        );

        for (file, expected_any) in [
            ("main.rs", &["rust"][..]),
            ("app.py", &["python3", "python"][..]),
            ("index.js", &["js"][..]),
            ("component.ts", &["typescript", "typescript-jsx", "js"][..]),
            ("hello.c", &["c"][..]),
            ("hello.cpp", &["cpp"][..]),
            ("page.html", &["html"][..]),
            ("style.css", &["css"][..]),
            ("config.json", &["json"][..]),
            ("Cargo.toml", &["toml", "ini"][..]),
            ("README.md", &["markdown"][..]),
            ("script.sh", &["sh"][..]),
            ("query.sql", &["sql"][..]),
            ("Makefile", &["makefile"][..]),
        ] {
            let detected = detect_language(Path::new(file))
                .unwrap_or_else(|| panic!("expected language detection for {file}"));
            assert!(
                expected_any.contains(&detected.id().as_str()),
                "file {file} detected as '{}', expected one of {:?}",
                detected.id(),
                expected_any
            );
        }
    }
}
