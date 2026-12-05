use crate::document::{COMMON_LANGUAGE_IDS, DocumentTab, available_languages};
use crate::encoding::TextEncoding;
use crate::preferences::{MAX_FONT_SIZE, MIN_FONT_SIZE, Preferences};
use crate::prefs_dialog::show_preferences_dialog;
use crate::session::{SessionState, SessionStore};
use gtk4::gio;
use gtk4::glib;
use gtk4::prelude::*;
use sourceview5::prelude::*;
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;

const APP_CSS: &str = r#"
.editor-toolbar {
    padding: 4px 8px;
    border-bottom: 1px solid alpha(@borders, 0.8);
}
.editor-toolbar button {
    padding: 4px 8px;
}
.editor-statusbar {
    padding: 3px 10px;
    border-top: 1px solid alpha(@borders, 0.8);
    font-size: 0.9em;
}
.editor-statusbar button {
    padding: 2px 8px;
    min-height: 22px;
}
.tab-close-btn {
    padding: 0px 2px;
    min-width: 18px;
    min-height: 18px;
}
.find-bar {
    padding: 6px 10px;
    border-bottom: 1px solid alpha(@borders, 0.8);
}
"#;

fn make_toolbar_button(icon_name: &str, label: &str, tooltip: &str) -> gtk4::Button {
    let bx = gtk4::Box::new(gtk4::Orientation::Horizontal, 5);
    let icon = gtk4::Image::from_icon_name(icon_name);
    let lbl = gtk4::Label::new(Some(label));
    bx.append(&icon);
    bx.append(&lbl);

    let btn = gtk4::Button::builder()
        .child(&bx)
        .tooltip_text(tooltip)
        .focusable(false)
        .build();
    btn.add_css_class("flat");
    btn
}

fn make_icon_button(icon_name: &str, tooltip: &str) -> gtk4::Button {
    let btn = gtk4::Button::builder()
        .icon_name(icon_name)
        .tooltip_text(tooltip)
        .focusable(false)
        .build();
    btn.add_css_class("flat");
    btn
}

#[derive(Clone)]
pub struct EditorWindow {
    pub window: gtk4::ApplicationWindow,
    notebook: gtk4::Notebook,
    tabs: Rc<RefCell<Vec<DocumentTab>>>,
    next_tab_id: Rc<Cell<u64>>,
    untitled_counter: Rc<Cell<u32>>,
    prefs: Rc<RefCell<Preferences>>,
    font_css: gtk4::CssProvider,
    session_store: SessionStore,

    // Status bar widgets
    status_message: gtk4::Label,
    cursor_label: gtk4::Label,
    line_ending_btn: gtk4::Button,
    encoding_btn: gtk4::MenuButton,
    language_btn: gtk4::MenuButton,

    // Find & replace bar widgets
    find_revealer: gtk4::Revealer,
    find_entry: gtk4::SearchEntry,
    replace_entry: gtk4::Entry,
    case_check: gtk4::CheckButton,
    find_status_label: gtk4::Label,
}

impl EditorWindow {
    pub fn new(app: &gtk4::Application) -> Self {
        let prefs = Preferences::load();
        let session_store = SessionStore::default();
        let saved_session = session_store.load();

        // Install base application CSS + dynamic font CSS + local icon search path
        if let Some(display) = gtk4::gdk::Display::default() {
            let icon_theme = gtk4::IconTheme::for_display(&display);
            let local_icons = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data/icons");
            if local_icons.is_dir() {
                icon_theme.add_search_path(&local_icons);
            }
            let base_provider = gtk4::CssProvider::new();
            base_provider.load_from_data(APP_CSS);
            gtk4::style_context_add_provider_for_display(
                &display,
                &base_provider,
                gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
            );
        }

        let font_css = gtk4::CssProvider::new();
        font_css.load_from_data(&prefs.editor_css());
        if let Some(display) = gtk4::gdk::Display::default() {
            gtk4::style_context_add_provider_for_display(
                &display,
                &font_css,
                gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION + 1,
            );
        }

        let window = gtk4::ApplicationWindow::builder()
            .application(app)
            .title("Midnight Text Editor")
            .icon_name("org.midnight.TextEditor")
            .default_width(saved_session.window_width.max(640))
            .default_height(saved_session.window_height.max(420))
            .build();

        let root = gtk4::Box::new(gtk4::Orientation::Vertical, 0);

        // === Toolbar ===
        let toolbar = gtk4::Box::new(gtk4::Orientation::Horizontal, 4);
        toolbar.add_css_class("editor-toolbar");

        let new_btn = make_toolbar_button("document-new-symbolic", "New", "New tab (Ctrl+N)");
        let open_btn = make_toolbar_button("document-open-symbolic", "Open", "Open file (Ctrl+O)");
        let save_btn = make_toolbar_button("document-save-symbolic", "Save", "Save file (Ctrl+S)");
        let save_as_btn = make_toolbar_button(
            "document-save-as-symbolic",
            "Save As",
            "Save file as... (Ctrl+Shift+S)",
        );

        let copy_btn = make_toolbar_button("edit-copy-symbolic", "Copy", "Copy selection (Ctrl+C)");
        let paste_btn = make_toolbar_button(
            "edit-paste-symbolic",
            "Paste",
            "Paste from clipboard (Ctrl+V)",
        );
        let cut_btn = make_icon_button("edit-cut-symbolic", "Cut selection (Ctrl+X)");

        let undo_btn = make_icon_button("edit-undo-symbolic", "Undo (Ctrl+Z)");
        let redo_btn = make_icon_button("edit-redo-symbolic", "Redo (Ctrl+Shift+Z)");
        let find_btn = make_toolbar_button("edit-find-symbolic", "Find", "Find & Replace (Ctrl+F)");

        let toolbar_spacer = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
        toolbar_spacer.set_hexpand(true);

        let prefs_btn = make_toolbar_button(
            "preferences-system-symbolic",
            "Preferences",
            "Preferences (Ctrl+,)",
        );

        toolbar.append(&new_btn);
        toolbar.append(&open_btn);
        toolbar.append(&save_btn);
        toolbar.append(&save_as_btn);
        toolbar.append(&gtk4::Separator::new(gtk4::Orientation::Vertical));
        toolbar.append(&copy_btn);
        toolbar.append(&paste_btn);
        toolbar.append(&cut_btn);
        toolbar.append(&gtk4::Separator::new(gtk4::Orientation::Vertical));
        toolbar.append(&undo_btn);
        toolbar.append(&redo_btn);
        toolbar.append(&find_btn);
        toolbar.append(&toolbar_spacer);
        toolbar.append(&prefs_btn);
        root.append(&toolbar);

        // === Find & Replace Bar ===
        let find_revealer = gtk4::Revealer::builder()
            .transition_type(gtk4::RevealerTransitionType::SlideDown)
            .reveal_child(false)
            .build();

        let find_bar = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
        find_bar.add_css_class("find-bar");

        let find_entry = gtk4::SearchEntry::builder()
            .placeholder_text("Find...")
            .width_chars(24)
            .build();
        let find_prev_btn = make_icon_button("go-up-symbolic", "Previous match (Shift+Enter)");
        let find_next_btn = make_icon_button("go-down-symbolic", "Next match (Enter)");
        let case_check = gtk4::CheckButton::with_label("Match case");

        let replace_entry = gtk4::Entry::builder()
            .placeholder_text("Replace with...")
            .width_chars(20)
            .build();
        let replace_btn = gtk4::Button::with_label("Replace");
        replace_btn.add_css_class("flat");
        let replace_all_btn = gtk4::Button::with_label("Replace All");
        replace_all_btn.add_css_class("flat");

        let find_status_label = gtk4::Label::new(None);
        find_status_label.set_hexpand(true);
        find_status_label.set_halign(gtk4::Align::Start);
        find_status_label.add_css_class("dim-label");

        let close_find_btn = make_icon_button("window-close-symbolic", "Close find bar (Esc)");

        find_bar.append(&find_entry);
        find_bar.append(&find_prev_btn);
        find_bar.append(&find_next_btn);
        find_bar.append(&case_check);
        find_bar.append(&gtk4::Separator::new(gtk4::Orientation::Vertical));
        find_bar.append(&replace_entry);
        find_bar.append(&replace_btn);
        find_bar.append(&replace_all_btn);
        find_bar.append(&find_status_label);
        find_bar.append(&close_find_btn);
        find_revealer.set_child(Some(&find_bar));
        root.append(&find_revealer);

        // === Notebook (Tabs) ===
        let notebook = gtk4::Notebook::builder()
            .scrollable(true)
            .show_border(false)
            .hexpand(true)
            .vexpand(true)
            .build();

        let tab_add_btn = make_icon_button("list-add-symbolic", "New tab (Ctrl+N)");
        notebook.set_action_widget(&tab_add_btn, gtk4::PackType::End);
        root.append(&notebook);

        // === Status Bar ===
        let statusbar = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
        statusbar.add_css_class("editor-statusbar");

        let status_message = gtk4::Label::new(Some("Ready"));
        status_message.set_halign(gtk4::Align::Start);
        status_message.set_hexpand(true);
        status_message.set_ellipsize(gtk4::pango::EllipsizeMode::Middle);

        let cursor_label = gtk4::Label::new(Some("Ln 1, Col 1"));
        cursor_label.set_margin_end(4);

        let line_ending_btn = gtk4::Button::with_label("LF");
        line_ending_btn.add_css_class("flat");
        line_ending_btn.set_tooltip_text(Some("Click to toggle line ending (LF / CRLF)"));
        line_ending_btn.set_focusable(false);

        let encoding_btn = gtk4::MenuButton::builder()
            .label("UTF-8")
            .tooltip_text("Select file encoding or reopen with another encoding")
            .direction(gtk4::ArrowType::Up)
            .focusable(false)
            .build();
        encoding_btn.add_css_class("flat");

        let language_btn = gtk4::MenuButton::builder()
            .label("Plain Text")
            .tooltip_text("Select syntax highlighting language")
            .direction(gtk4::ArrowType::Up)
            .focusable(false)
            .build();
        language_btn.add_css_class("flat");

        statusbar.append(&status_message);
        statusbar.append(&cursor_label);
        statusbar.append(&gtk4::Separator::new(gtk4::Orientation::Vertical));
        statusbar.append(&line_ending_btn);
        statusbar.append(&encoding_btn);
        statusbar.append(&language_btn);
        root.append(&statusbar);

        window.set_child(Some(&root));

        let editor = Self {
            window,
            notebook,
            tabs: Rc::new(RefCell::new(Vec::new())),
            next_tab_id: Rc::new(Cell::new(1)),
            untitled_counter: Rc::new(Cell::new(1)),
            prefs: Rc::new(RefCell::new(prefs)),
            font_css,
            session_store,
            status_message,
            cursor_label,
            line_ending_btn,
            encoding_btn,
            language_btn,
            find_revealer,
            find_entry,
            replace_entry,
            case_check,
            find_status_label,
        };

        editor.setup_popovers();
        editor.connect_toolbar(
            &new_btn,
            &tab_add_btn,
            &open_btn,
            &save_btn,
            &save_as_btn,
            &copy_btn,
            &paste_btn,
            &cut_btn,
            &undo_btn,
            &redo_btn,
            &find_btn,
            &prefs_btn,
        );
        editor.connect_find_bar(
            &find_prev_btn,
            &find_next_btn,
            &replace_btn,
            &replace_all_btn,
            &close_find_btn,
        );
        editor.connect_window_signals(app);

        // Restore previous session tabs if enabled
        editor.restore_session(&saved_session);

        editor
    }

    pub fn present(&self) {
        self.window.present();
        if let Some(tab) = self.active_tab() {
            tab.view.grab_focus();
        }
    }

    pub fn set_status(&self, msg: &str) {
        self.status_message.set_text(msg);
    }

    fn alloc_tab_id(&self) -> u64 {
        let id = self.next_tab_id.get();
        self.next_tab_id.set(id + 1);
        id
    }

    fn next_untitled_name(&self) -> String {
        let n = self.untitled_counter.get();
        self.untitled_counter.set(n + 1);
        format!("Untitled {n}")
    }

    pub fn active_tab(&self) -> Option<DocumentTab> {
        let page_num = self.notebook.current_page()?;
        let page = self.notebook.nth_page(Some(page_num))?;
        self.tab_for_widget(&page)
    }

    fn tab_for_widget(&self, widget: &gtk4::Widget) -> Option<DocumentTab> {
        self.tabs
            .borrow()
            .iter()
            .find(|t| t.scrolled_window.upcast_ref::<gtk4::Widget>() == widget)
            .cloned()
    }

    fn tab_by_id(&self, id: u64) -> Option<DocumentTab> {
        self.tabs.borrow().iter().find(|t| t.id == id).cloned()
    }

    /// Returns tabs ordered according to their current visual order in the notebook.
    fn ordered_tabs(&self) -> Vec<DocumentTab> {
        let mut ordered = Vec::new();
        for idx in 0..self.notebook.n_pages() {
            if let Some(page) = self.notebook.nth_page(Some(idx))
                && let Some(tab) = self.tab_for_widget(&page)
            {
                ordered.push(tab);
            }
        }
        ordered
    }

    fn register_tab(&self, tab: DocumentTab, focus: bool) -> DocumentTab {
        let page_num = self
            .notebook
            .append_page(&tab.scrolled_window, Some(&tab.tab_box));
        self.notebook
            .set_tab_reorderable(&tab.scrolled_window, true);
        self.tabs.borrow_mut().push(tab.clone());

        // Wire close button on tab
        {
            let this = self.clone();
            let tab_id = tab.id;
            tab.close_button.connect_clicked(move |_| {
                this.request_close_tab(tab_id);
            });
        }

        // Wire middle-click on tab header to close
        {
            let gesture = gtk4::GestureClick::new();
            gesture.set_button(gtk4::gdk::BUTTON_MIDDLE);
            let this = self.clone();
            let tab_id = tab.id;
            gesture.connect_released(move |_, _, _, _| {
                this.request_close_tab(tab_id);
            });
            tab.tab_box.add_controller(gesture);
        }

        // Wire buffer modified & cursor change notifications
        {
            let this = self.clone();
            let tab_ref = tab.clone();
            tab.buffer.connect_changed(move |_| {
                tab_ref.mark_modified(true);
                if this.active_tab().map(|t| t.id) == Some(tab_ref.id) {
                    this.refresh_status_and_title();
                }
            });
        }
        {
            let this = self.clone();
            let tab_id = tab.id;
            tab.buffer.connect_cursor_position_notify(move |_| {
                if this.active_tab().map(|t| t.id) == Some(tab_id) {
                    this.refresh_cursor_label();
                }
            });
        }
        {
            let this = self.clone();
            let tab_id = tab.id;
            tab.buffer.connect_has_selection_notify(move |_| {
                if this.active_tab().map(|t| t.id) == Some(tab_id) {
                    this.refresh_cursor_label();
                }
            });
        }

        if focus {
            self.notebook.set_current_page(Some(page_num));
            self.refresh_status_and_title();
            tab.view.grab_focus();
        }

        tab
    }

    pub fn new_empty_tab(&self, focus: bool) -> DocumentTab {
        let id = self.alloc_tab_id();
        let name = self.next_untitled_name();
        let prefs = self.prefs.borrow().clone();
        let tab = DocumentTab::new_empty(id, name, &prefs);
        let tab = self.register_tab(tab, focus);
        self.save_session();
        tab
    }

    pub fn open_path(&self, path: &Path, explicit_encoding: Option<TextEncoding>) {
        let canonical = fs_canonicalize_or_clone(path);

        // If the file is already open in a tab, focus it instead of duplicating
        for existing in self.tabs.borrow().iter() {
            if let Some(existing_path) = existing.path()
                && fs_canonicalize_or_clone(&existing_path) == canonical
                && let Some(page_num) = self.notebook.page_num(&existing.scrolled_window)
            {
                self.notebook.set_current_page(Some(page_num));
                self.refresh_status_and_title();
                existing.view.grab_focus();
                self.set_status(&format!("Switched to {}", path.display()));
                return;
            }
        }

        let default_encoding = self.prefs.borrow().default_encoding;

        // Reuse the current tab if it is a single untouched empty untitled tab
        let reuse_tab = if self.tabs.borrow().len() == 1 {
            self.active_tab()
                .filter(|t| t.path().is_none() && !t.is_modified() && t.text().is_empty())
        } else {
            None
        };

        let target_tab = match reuse_tab {
            Some(t) => t,
            None => {
                let id = self.alloc_tab_id();
                let name = self.next_untitled_name();
                let prefs = self.prefs.borrow().clone();
                let tab = DocumentTab::new_empty(id, name, &prefs);
                self.register_tab(tab, true)
            }
        };

        match target_tab.load_file(path, explicit_encoding, default_encoding) {
            Ok(had_errors) => {
                self.refresh_status_and_title();
                let enc = target_tab.encoding().short_label();
                if had_errors {
                    self.set_status(&format!(
                        "Opened {} ({enc}) — some bytes could not be decoded cleanly; try reopening with another encoding",
                        path.display()
                    ));
                } else {
                    self.set_status(&format!("Opened {} ({enc})", path.display()));
                }
                self.save_session();
            }
            Err(err) => {
                self.show_error("Could not open file", &format!("{err:#}"));
            }
        }
    }

    pub fn show_open_dialog(&self) {
        let dialog = gtk4::FileDialog::builder()
            .title("Open File")
            .modal(true)
            .build();

        if let Some(dir) = self
            .active_tab()
            .and_then(|t| t.path())
            .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        {
            dialog.set_initial_folder(Some(&gio::File::for_path(dir)));
        }

        let this = self.clone();
        dialog.open_multiple(Some(&self.window), gio::Cancellable::NONE, move |res| {
            if let Ok(list) = res {
                for i in 0..list.n_items() {
                    if let Some(obj) = list.item(i)
                        && let Ok(file) = obj.downcast::<gio::File>()
                        && let Some(path) = file.path()
                    {
                        this.open_path(&path, None);
                    }
                }
            }
        });
    }

    pub fn save_active_tab(&self) {
        if let Some(tab) = self.active_tab() {
            self.save_tab(&tab, None);
        }
    }

    pub fn save_active_tab_as(&self) {
        if let Some(tab) = self.active_tab() {
            self.show_save_as_dialog(&tab, None);
        }
    }

    fn save_tab(&self, tab: &DocumentTab, on_saved: Option<Box<dyn FnOnce()>>) {
        if let Some(path) = tab.path() {
            match tab.save_to_path(&path) {
                Ok(had_unmappable) => {
                    self.refresh_status_and_title();
                    let enc = tab.encoding().short_label();
                    if had_unmappable {
                        self.set_status(&format!(
                            "Saved {} ({enc}) — warning: some characters were unmappable in {enc}",
                            path.display()
                        ));
                    } else {
                        self.set_status(&format!("Saved {} ({enc})", path.display()));
                    }
                    self.save_session();
                    if let Some(cb) = on_saved {
                        cb();
                    }
                }
                Err(err) => {
                    self.show_error("Could not save file", &format!("{err:#}"));
                }
            }
        } else {
            self.show_save_as_dialog(tab, on_saved);
        }
    }

    fn show_save_as_dialog(&self, tab: &DocumentTab, on_saved: Option<Box<dyn FnOnce()>>) {
        let dialog = gtk4::FileDialog::builder()
            .title("Save File As")
            .modal(true)
            .build();

        if let Some(path) = tab.path() {
            if let Some(parent) = path.parent() {
                dialog.set_initial_folder(Some(&gio::File::for_path(parent)));
            }
            if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                dialog.set_initial_name(Some(name));
            }
        } else {
            dialog.set_initial_name(Some(&format!("{}.txt", tab.base_title())));
        }

        let this = self.clone();
        let tab = tab.clone();
        let on_saved = RefCell::new(on_saved);
        dialog.save(Some(&self.window), gio::Cancellable::NONE, move |res| {
            if let Ok(file) = res
                && let Some(path) = file.path() {
                    match tab.save_to_path(&path) {
                        Ok(had_unmappable) => {
                            this.refresh_status_and_title();
                            let enc = tab.encoding().short_label();
                            if had_unmappable {
                                this.set_status(&format!(
                                    "Saved {} ({enc}) — warning: some characters were unmappable in {enc}",
                                    path.display()
                                ));
                            } else {
                                this.set_status(&format!("Saved {} ({enc})", path.display()));
                            }
                            this.save_session();
                            if let Some(cb) = on_saved.borrow_mut().take() {
                                cb();
                            }
                        }
                        Err(err) => {
                            this.show_error("Could not save file", &format!("{err:#}"));
                        }
                    }
                }
        });
    }

    pub fn request_close_tab(&self, tab_id: u64) {
        let Some(tab) = self.tab_by_id(tab_id) else {
            return;
        };

        if !tab.is_modified() {
            self.force_close_tab(tab_id);
            return;
        }

        let title = tab.base_title();
        let alert = gtk4::AlertDialog::builder()
            .modal(true)
            .message(format!("Save changes to \"{title}\" before closing?"))
            .detail("Your unsaved changes will be lost if you close this tab without saving.")
            .buttons(["Save", "Discard", "Cancel"])
            .default_button(0)
            .cancel_button(2)
            .build();

        let this = self.clone();
        let tab_clone = tab.clone();
        alert.choose(Some(&self.window), gio::Cancellable::NONE, move |res| {
            match res {
                Ok(0) => {
                    // Save, then close
                    let this_inner = this.clone();
                    this.save_tab(
                        &tab_clone,
                        Some(Box::new(move || {
                            this_inner.force_close_tab(tab_id);
                        })),
                    );
                }
                Ok(1) => {
                    // Discard & close
                    this.force_close_tab(tab_id);
                }
                _ => {} // Cancel
            }
        });
    }

    fn force_close_tab(&self, tab_id: u64) {
        let pos = self.tabs.borrow().iter().position(|t| t.id == tab_id);
        let Some(idx) = pos else {
            return;
        };
        let tab = self.tabs.borrow_mut().remove(idx);
        if let Some(page_num) = self.notebook.page_num(&tab.scrolled_window) {
            self.notebook.remove_page(Some(page_num));
        }

        if self.tabs.borrow().is_empty() {
            self.new_empty_tab(true);
        } else {
            self.refresh_status_and_title();
            self.save_session();
        }
    }

    pub fn apply_preferences(&self, new_prefs: &Preferences) {
        let mut normalized = new_prefs.clone();
        normalized.clamp();
        *self.prefs.borrow_mut() = normalized.clone();
        self.font_css.load_from_data(&normalized.editor_css());

        for tab in self.tabs.borrow().iter() {
            tab.apply_preferences(&normalized);
        }

        if let Err(err) = normalized.save() {
            self.set_status(&format!("Warning: could not save preferences: {err}"));
        }
    }

    fn adjust_font_size(&self, delta: Option<f64>) {
        let mut prefs = self.prefs.borrow().clone();
        match delta {
            Some(d) => prefs.font_size = (prefs.font_size + d).clamp(MIN_FONT_SIZE, MAX_FONT_SIZE),
            None => prefs.font_size = Preferences::default().font_size,
        }
        self.apply_preferences(&prefs);
        self.set_status(&format!(
            "Font: {} {:.1}pt",
            prefs.font_family, prefs.font_size
        ));
    }

    fn restore_session(&self, saved: &SessionState) {
        let should_restore = self.prefs.borrow().restore_tabs_on_startup;
        let default_encoding = self.prefs.borrow().default_encoding;
        let mut restored_any = false;

        if should_restore && !saved.tabs.is_empty() {
            let prefs = self.prefs.borrow().clone();
            for snap in &saved.tabs {
                let draft = snap
                    .draft_id
                    .as_deref()
                    .and_then(|id| self.session_store.read_draft(id));

                // Skip stale tabs whose file disappeared AND have no saved draft
                if draft.is_none()
                    && let Some(ref p) = snap.path
                    && !p.exists()
                {
                    continue;
                }

                let id = self.alloc_tab_id();
                let title = if snap.title.is_empty() {
                    self.next_untitled_name()
                } else {
                    if let Some(rest) = snap.title.strip_prefix("Untitled ")
                        && let Ok(num) = rest.trim().parse::<u32>()
                        && num >= self.untitled_counter.get()
                    {
                        self.untitled_counter.set(num + 1);
                    }
                    snap.title.clone()
                };
                let tab = DocumentTab::new_empty(id, title, &prefs);
                if tab
                    .load_from_snapshot(snap, draft, default_encoding)
                    .is_ok()
                {
                    self.register_tab(tab, false);
                    restored_any = true;
                }
            }
        }

        if !restored_any {
            self.new_empty_tab(true);
        } else {
            let count = self.notebook.n_pages();
            if count > 0 {
                let target = (saved.active_tab as u32).min(count - 1);
                self.notebook.set_current_page(Some(target));
            }
            self.refresh_status_and_title();
            self.set_status(&format!("Restored {} tab(s)", self.notebook.n_pages()));
        }
    }

    pub fn save_session(&self) {
        let ordered = self.ordered_tabs();
        let mut tab_snaps = Vec::with_capacity(ordered.len());
        let mut drafts = Vec::new();

        for (idx, tab) in ordered.iter().enumerate() {
            let (snap, draft_opt) = tab.snapshot(idx);
            tab_snaps.push(snap);
            if let Some(pair) = draft_opt {
                drafts.push(pair);
            }
        }

        let (def_w, def_h) = self.window.default_size();
        let cur_w = self.window.width();
        let cur_h = self.window.height();
        let width = if cur_w > 0 {
            cur_w
        } else if def_w > 0 {
            def_w
        } else {
            1120
        };
        let height = if cur_h > 0 {
            cur_h
        } else if def_h > 0 {
            def_h
        } else {
            760
        };
        let state = SessionState {
            window_width: width,
            window_height: height,
            active_tab: self.notebook.current_page().unwrap_or(0) as usize,
            tabs: tab_snaps,
        };

        let _ = self.session_store.save(&state, &drafts);
    }

    fn refresh_cursor_label(&self) {
        if let Some(tab) = self.active_tab() {
            let (line, col, sel) = tab.cursor_info();
            if sel > 0 {
                self.cursor_label
                    .set_text(&format!("Ln {line}, Col {col} ({sel} sel)"));
            } else {
                self.cursor_label.set_text(&format!("Ln {line}, Col {col}"));
            }
        }
    }

    fn refresh_status_and_title(&self) {
        if let Some(tab) = self.active_tab() {
            let title = tab.display_title();
            self.window
                .set_title(Some(&format!("{title} — Midnight Text Editor")));
            self.line_ending_btn.set_label(tab.line_ending().label());
            self.encoding_btn.set_label(tab.encoding().short_label());
            self.language_btn.set_label(&tab.language_display_name());
            self.refresh_cursor_label();
        } else {
            self.window.set_title(Some("Midnight Text Editor"));
        }
    }

    fn setup_popovers(&self) {
        // === Encoding Popover (Save as Encoding + Reopen with Encoding) ===
        let enc_popover = gtk4::Popover::new();
        let enc_root = gtk4::Box::new(gtk4::Orientation::Vertical, 8);
        enc_root.set_margin_top(8);
        enc_root.set_margin_bottom(8);
        enc_root.set_margin_start(8);
        enc_root.set_margin_end(8);
        enc_root.set_size_request(280, 340);

        let mode_box = gtk4::Box::new(gtk4::Orientation::Horizontal, 4);
        mode_box.add_css_class("linked");
        let save_mode_btn = gtk4::ToggleButton::with_label("Save with Encoding");
        save_mode_btn.set_active(true);
        save_mode_btn.set_hexpand(true);
        let reopen_mode_btn = gtk4::ToggleButton::with_label("Reopen with Encoding");
        reopen_mode_btn.set_group(Some(&save_mode_btn));
        reopen_mode_btn.set_hexpand(true);
        mode_box.append(&save_mode_btn);
        mode_box.append(&reopen_mode_btn);
        enc_root.append(&mode_box);

        let enc_hint = gtk4::Label::new(Some("Choose the encoding used when saving this tab:"));
        enc_hint.set_halign(gtk4::Align::Start);
        enc_hint.add_css_class("dim-label");
        enc_root.append(&enc_hint);

        let enc_scroller = gtk4::ScrolledWindow::builder()
            .vexpand(true)
            .hscrollbar_policy(gtk4::PolicyType::Never)
            .build();
        let enc_list = gtk4::Box::new(gtk4::Orientation::Vertical, 2);
        let mut enc_buttons: Vec<(TextEncoding, gtk4::Button)> = Vec::new();

        for &enc in TextEncoding::ALL {
            let btn = gtk4::Button::with_label(enc.display_name());
            btn.add_css_class("flat");
            if let Some(child) = btn.child() {
                child.set_halign(gtk4::Align::Start);
            }
            let this = self.clone();
            let popover_ref = enc_popover.clone();
            let reopen_toggle = reopen_mode_btn.clone();
            btn.connect_clicked(move |_| {
                popover_ref.popdown();
                let Some(tab) = this.active_tab() else {
                    return;
                };
                if reopen_toggle.is_active() {
                    if tab.path().is_none() {
                        this.set_status(
                            "Save the file first before reopening with another encoding",
                        );
                        return;
                    }
                    match tab.reopen_with_encoding(enc) {
                        Ok(had_errors) => {
                            this.refresh_status_and_title();
                            this.save_session();
                            if had_errors {
                                this.set_status(&format!(
                                    "Reopened as {} (some bytes were invalid in this encoding)",
                                    enc.display_name()
                                ));
                            } else {
                                this.set_status(&format!("Reopened as {}", enc.display_name()));
                            }
                        }
                        Err(err) => {
                            this.show_error("Reopen failed", &format!("{err:#}"));
                        }
                    }
                } else {
                    tab.set_encoding(enc);
                    this.refresh_status_and_title();
                    this.save_session();
                    this.set_status(&format!("Save encoding set to {}", enc.display_name()));
                }
            });
            enc_list.append(&btn);
            enc_buttons.push((enc, btn));
        }

        enc_scroller.set_child(Some(&enc_list));
        enc_root.append(&enc_scroller);
        enc_popover.set_child(Some(&enc_root));

        {
            let hint = enc_hint.clone();
            let reopen_toggle = reopen_mode_btn.clone();
            save_mode_btn.connect_toggled(move |btn| {
                if btn.is_active() {
                    hint.set_text("Choose the encoding used when saving this tab:");
                } else if reopen_toggle.is_active() {
                    hint.set_text("Reload file from disk using the chosen encoding:");
                }
            });
        }
        {
            let this = self.clone();
            let reopen_toggle = reopen_mode_btn.clone();
            let save_toggle = save_mode_btn.clone();
            let enc_buttons = Rc::new(enc_buttons);
            enc_popover.connect_show(move |_| {
                let active_tab = this.active_tab();
                let has_path = active_tab.as_ref().and_then(|t| t.path()).is_some();
                let active_enc = active_tab.map(|t| t.encoding());
                reopen_toggle.set_sensitive(has_path);
                if !has_path {
                    save_toggle.set_active(true);
                }
                for (enc, btn) in enc_buttons.iter() {
                    if Some(*enc) == active_enc {
                        btn.set_label(&format!("✓ {}", enc.display_name()));
                    } else {
                        btn.set_label(&format!("   {}", enc.display_name()));
                    }
                    if let Some(child) = btn.child() {
                        child.set_halign(gtk4::Align::Start);
                    }
                }
            });
        }
        self.encoding_btn.set_popover(Some(&enc_popover));

        // === Language Popover (Searchable, Common Languages First) ===
        let lang_popover = gtk4::Popover::new();
        let lang_root = gtk4::Box::new(gtk4::Orientation::Vertical, 6);
        lang_root.set_margin_top(8);
        lang_root.set_margin_bottom(8);
        lang_root.set_margin_start(8);
        lang_root.set_margin_end(8);
        lang_root.set_size_request(260, 360);

        let lang_search = gtk4::SearchEntry::builder()
            .placeholder_text("Filter languages...")
            .build();
        lang_root.append(&lang_search);

        let lang_scroller = gtk4::ScrolledWindow::builder()
            .vexpand(true)
            .hscrollbar_policy(gtk4::PolicyType::Never)
            .build();
        let lang_list = gtk4::Box::new(gtk4::Orientation::Vertical, 2);

        let all_langs = available_languages();
        let mut buttons: Vec<(String, gtk4::Button)> = Vec::new();

        // Plain Text entry
        let plain_btn = gtk4::Button::with_label("Plain Text");
        plain_btn.add_css_class("flat");
        if let Some(c) = plain_btn.child() {
            c.set_halign(gtk4::Align::Start);
        }
        {
            let this = self.clone();
            let pop = lang_popover.clone();
            plain_btn.connect_clicked(move |_| {
                pop.popdown();
                if let Some(tab) = this.active_tab() {
                    tab.set_language(None, true);
                    this.refresh_status_and_title();
                    this.save_session();
                    this.set_status("Syntax highlighting: Plain Text");
                }
            });
        }
        lang_list.append(&plain_btn);
        buttons.push(("plain text".to_string(), plain_btn));

        let common_header = gtk4::Label::new(Some("Common Languages"));
        common_header.set_halign(gtk4::Align::Start);
        common_header.add_css_class("dim-label");
        common_header.set_margin_top(4);
        lang_list.append(&common_header);

        let mut seen_common = std::collections::HashSet::new();
        for &cid in COMMON_LANGUAGE_IDS {
            if let Some(info) = all_langs.iter().find(|l| l.id == cid) {
                seen_common.insert(info.id.clone());
                let btn = self.make_language_button(&info.id, &info.name, &lang_popover);
                lang_list.append(&btn);
                buttons.push((
                    format!("{} {}", info.name.to_lowercase(), info.id.to_lowercase()),
                    btn,
                ));
            }
        }

        let other_header = gtk4::Label::new(Some("All Languages"));
        other_header.set_halign(gtk4::Align::Start);
        other_header.add_css_class("dim-label");
        other_header.set_margin_top(6);
        lang_list.append(&other_header);

        for info in &all_langs {
            if seen_common.contains(&info.id) {
                continue;
            }
            let btn = self.make_language_button(&info.id, &info.name, &lang_popover);
            lang_list.append(&btn);
            buttons.push((
                format!(
                    "{} {} {}",
                    info.name.to_lowercase(),
                    info.id.to_lowercase(),
                    info.section.to_lowercase()
                ),
                btn,
            ));
        }

        let buttons_rc = Rc::new(buttons);
        {
            let buttons_rc = buttons_rc.clone();
            let common_header = common_header.clone();
            let other_header = other_header.clone();
            lang_search.connect_search_changed(move |entry| {
                let q = entry.text().trim().to_lowercase();
                let filtering = !q.is_empty();
                common_header.set_visible(!filtering);
                other_header.set_visible(!filtering);
                for (key, btn) in buttons_rc.iter() {
                    btn.set_visible(!filtering || key.contains(&q));
                }
            });
        }
        {
            let lang_search = lang_search.clone();
            lang_popover.connect_show(move |_| {
                lang_search.set_text("");
                lang_search.grab_focus();
            });
        }

        lang_scroller.set_child(Some(&lang_list));
        lang_root.append(&lang_scroller);
        lang_popover.set_child(Some(&lang_root));
        self.language_btn.set_popover(Some(&lang_popover));

        // === Line Ending Toggle ===
        {
            let this = self.clone();
            self.line_ending_btn.connect_clicked(move |_| {
                if let Some(tab) = this.active_tab() {
                    let next = tab.line_ending().next();
                    tab.set_line_ending(next);
                    this.refresh_status_and_title();
                    this.save_session();
                    this.set_status(&format!("Line ending set to {}", next.label()));
                }
            });
        }
    }

    fn make_language_button(
        &self,
        lang_id: &str,
        lang_name: &str,
        popover: &gtk4::Popover,
    ) -> gtk4::Button {
        let btn = gtk4::Button::with_label(lang_name);
        btn.add_css_class("flat");
        if let Some(c) = btn.child() {
            c.set_halign(gtk4::Align::Start);
        }
        let this = self.clone();
        let id = lang_id.to_string();
        let name = lang_name.to_string();
        let pop = popover.clone();
        btn.connect_clicked(move |_| {
            pop.popdown();
            if let Some(tab) = this.active_tab() {
                tab.set_language(Some(&id), true);
                this.refresh_status_and_title();
                this.save_session();
                this.set_status(&format!("Syntax highlighting: {name}"));
            }
        });
        btn
    }

    #[allow(clippy::too_many_arguments)]
    fn connect_toolbar(
        &self,
        new_btn: &gtk4::Button,
        tab_add_btn: &gtk4::Button,
        open_btn: &gtk4::Button,
        save_btn: &gtk4::Button,
        save_as_btn: &gtk4::Button,
        copy_btn: &gtk4::Button,
        paste_btn: &gtk4::Button,
        cut_btn: &gtk4::Button,
        undo_btn: &gtk4::Button,
        redo_btn: &gtk4::Button,
        find_btn: &gtk4::Button,
        prefs_btn: &gtk4::Button,
    ) {
        {
            let this = self.clone();
            new_btn.connect_clicked(move |_| {
                this.new_empty_tab(true);
            });
        }
        {
            let this = self.clone();
            tab_add_btn.connect_clicked(move |_| {
                this.new_empty_tab(true);
            });
        }
        {
            let this = self.clone();
            open_btn.connect_clicked(move |_| {
                this.show_open_dialog();
            });
        }
        {
            let this = self.clone();
            save_btn.connect_clicked(move |_| {
                this.save_active_tab();
            });
        }
        {
            let this = self.clone();
            save_as_btn.connect_clicked(move |_| {
                this.save_active_tab_as();
            });
        }
        {
            let this = self.clone();
            copy_btn.connect_clicked(move |_| {
                if let Some(tab) = this.active_tab() {
                    tab.copy_selection();
                    tab.view.grab_focus();
                    this.set_status("Copied selection to clipboard");
                }
            });
        }
        {
            let this = self.clone();
            paste_btn.connect_clicked(move |_| {
                if let Some(tab) = this.active_tab() {
                    tab.paste_clipboard();
                    tab.view.grab_focus();
                    this.set_status("Pasted from clipboard");
                }
            });
        }
        {
            let this = self.clone();
            cut_btn.connect_clicked(move |_| {
                if let Some(tab) = this.active_tab() {
                    tab.cut_selection();
                    tab.view.grab_focus();
                    this.set_status("Cut selection to clipboard");
                }
            });
        }
        {
            let this = self.clone();
            undo_btn.connect_clicked(move |_| {
                if let Some(tab) = this.active_tab() {
                    tab.undo();
                    tab.view.grab_focus();
                }
            });
        }
        {
            let this = self.clone();
            redo_btn.connect_clicked(move |_| {
                if let Some(tab) = this.active_tab() {
                    tab.redo();
                    tab.view.grab_focus();
                }
            });
        }
        {
            let this = self.clone();
            find_btn.connect_clicked(move |_| {
                this.toggle_find_bar();
            });
        }
        {
            let this = self.clone();
            prefs_btn.connect_clicked(move |_| {
                this.open_preferences();
            });
        }
    }

    fn toggle_find_bar(&self) {
        let reveal = !self.find_revealer.reveals_child();
        self.find_revealer.set_reveal_child(reveal);
        if reveal {
            if let Some(tab) = self.active_tab()
                && let Some((s, e)) = tab.buffer.selection_bounds()
            {
                let sel = tab.buffer.text(&s, &e, false);
                if !sel.is_empty() && !sel.contains('\n') {
                    self.find_entry.set_text(&sel);
                }
            }
            self.find_entry.grab_focus();
            self.find_entry.select_region(0, -1);
            self.sync_search_settings();
        } else {
            for tab in self.tabs.borrow().iter() {
                tab.search_settings.set_search_text(None);
            }
            self.find_status_label.set_text("");
            if let Some(tab) = self.active_tab() {
                tab.view.grab_focus();
            }
        }
    }

    fn sync_search_settings(&self) {
        let query = self.find_entry.text();
        let search_opt = if query.is_empty() {
            None
        } else {
            Some(query.as_str())
        };
        let case_sensitive = self.case_check.is_active();
        if let Some(tab) = self.active_tab() {
            tab.search_settings.set_case_sensitive(case_sensitive);
            tab.search_settings.set_search_text(search_opt);
        }
    }

    fn find_next(&self, forward: bool) {
        self.sync_search_settings();
        let Some(tab) = self.active_tab() else {
            return;
        };
        if self.find_entry.text().is_empty() {
            self.find_status_label.set_text("");
            return;
        }

        let start_iter = if let Some((s, e)) = tab.buffer.selection_bounds() {
            if forward { e } else { s }
        } else {
            tab.buffer.iter_at_mark(&tab.buffer.get_insert())
        };

        let found = if forward {
            tab.search_context.forward(&start_iter)
        } else {
            tab.search_context.backward(&start_iter)
        };

        if let Some((mut m_start, m_end, wrapped)) = found {
            tab.buffer.select_range(&m_start, &m_end);
            tab.view.scroll_to_iter(&mut m_start, 0.15, false, 0.0, 0.0);
            let count = tab.search_context.occurrences_count();
            if count > 0 {
                let wrap_note = if wrapped { " (wrapped)" } else { "" };
                self.find_status_label
                    .set_text(&format!("{count} match(es){wrap_note}"));
            } else {
                self.find_status_label.set_text("Match found");
            }
        } else {
            self.find_status_label.set_text("No matches");
        }
    }

    fn connect_find_bar(
        &self,
        find_prev_btn: &gtk4::Button,
        find_next_btn: &gtk4::Button,
        replace_btn: &gtk4::Button,
        replace_all_btn: &gtk4::Button,
        close_find_btn: &gtk4::Button,
    ) {
        {
            let this = self.clone();
            self.find_entry.connect_search_changed(move |_| {
                this.sync_search_settings();
            });
        }
        {
            let this = self.clone();
            self.find_entry.connect_activate(move |_| {
                this.find_next(true);
            });
        }
        {
            let this = self.clone();
            self.find_entry.connect_stop_search(move |_| {
                if this.find_revealer.reveals_child() {
                    this.toggle_find_bar();
                }
            });
        }
        {
            let this = self.clone();
            self.case_check.connect_toggled(move |_| {
                this.sync_search_settings();
            });
        }
        {
            let this = self.clone();
            find_next_btn.connect_clicked(move |_| {
                this.find_next(true);
            });
        }
        {
            let this = self.clone();
            find_prev_btn.connect_clicked(move |_| {
                this.find_next(false);
            });
        }
        {
            let this = self.clone();
            replace_btn.connect_clicked(move |_| {
                this.sync_search_settings();
                let Some(tab) = this.active_tab() else {
                    return;
                };
                let replacement = this.replace_entry.text();
                if let Some((mut s, mut e)) = tab.buffer.selection_bounds()
                    && tab
                        .search_context
                        .replace(&mut s, &mut e, &replacement)
                        .is_ok()
                {
                    this.find_next(true);
                    return;
                }
                this.find_next(true);
            });
        }
        {
            let this = self.clone();
            replace_all_btn.connect_clicked(move |_| {
                this.sync_search_settings();
                let Some(tab) = this.active_tab() else {
                    return;
                };
                let replacement = this.replace_entry.text();
                match tab.search_context.replace_all(&replacement) {
                    Ok(n) => {
                        this.find_status_label
                            .set_text(&format!("Replaced {n} occurrence(s)"));
                    }
                    Err(err) => {
                        this.find_status_label.set_text(&format!("Error: {err}"));
                    }
                }
            });
        }
        {
            let this = self.clone();
            close_find_btn.connect_clicked(move |_| {
                if this.find_revealer.reveals_child() {
                    this.toggle_find_bar();
                }
            });
        }
    }

    pub fn open_preferences(&self) {
        let this = self.clone();
        let on_change: Rc<dyn Fn(&Preferences)> = Rc::new(move |updated| {
            this.apply_preferences(updated);
        });
        show_preferences_dialog(&self.window, self.prefs.clone(), on_change);
    }

    fn connect_window_signals(&self, app: &gtk4::Application) {
        // Tab switch & reorder updates
        {
            let this = self.clone();
            self.notebook.connect_switch_page(move |_, page, _| {
                if let Some(tab) = this.tab_for_widget(page) {
                    let title = tab.display_title();
                    this.window
                        .set_title(Some(&format!("{title} — Midnight Text Editor")));
                    this.line_ending_btn.set_label(tab.line_ending().label());
                    this.encoding_btn.set_label(tab.encoding().short_label());
                    this.language_btn.set_label(&tab.language_display_name());
                    let (line, col, sel) = tab.cursor_info();
                    if sel > 0 {
                        this.cursor_label
                            .set_text(&format!("Ln {line}, Col {col} ({sel} sel)"));
                    } else {
                        this.cursor_label.set_text(&format!("Ln {line}, Col {col}"));
                    }
                    if this.find_revealer.reveals_child() {
                        let q = this.find_entry.text();
                        tab.search_settings
                            .set_case_sensitive(this.case_check.is_active());
                        tab.search_settings.set_search_text(if q.is_empty() {
                            None
                        } else {
                            Some(&q)
                        });
                    }
                }
            });
        }
        {
            let this = self.clone();
            self.notebook.connect_page_reordered(move |_, _, _| {
                this.save_session();
            });
        }

        // Persist full session (including drafts) when closing window
        {
            let this = self.clone();
            self.window.connect_close_request(move |_| {
                this.save_session();
                glib::Propagation::Proceed
            });
        }

        // Window actions & keyboard shortcuts
        self.register_action(app, "new-tab", &["<Primary>n"], {
            let this = self.clone();
            move || {
                this.new_empty_tab(true);
            }
        });
        self.register_action(app, "open", &["<Primary>o"], {
            let this = self.clone();
            move || {
                this.show_open_dialog();
            }
        });
        self.register_action(app, "save", &["<Primary>s"], {
            let this = self.clone();
            move || {
                this.save_active_tab();
            }
        });
        self.register_action(app, "save-as", &["<Primary><Shift>s"], {
            let this = self.clone();
            move || {
                this.save_active_tab_as();
            }
        });
        self.register_action(app, "close-tab", &["<Primary>w"], {
            let this = self.clone();
            move || {
                if let Some(tab) = this.active_tab() {
                    this.request_close_tab(tab.id);
                }
            }
        });
        self.register_action(app, "find", &["<Primary>f"], {
            let this = self.clone();
            move || {
                this.toggle_find_bar();
            }
        });
        self.register_action(app, "preferences", &["<Primary>comma"], {
            let this = self.clone();
            move || {
                this.open_preferences();
            }
        });
        self.register_action(app, "zoom-in", &["<Primary>plus", "<Primary>equal"], {
            let this = self.clone();
            move || {
                this.adjust_font_size(Some(1.0));
            }
        });
        self.register_action(app, "zoom-out", &["<Primary>minus"], {
            let this = self.clone();
            move || {
                this.adjust_font_size(Some(-1.0));
            }
        });
        self.register_action(app, "zoom-reset", &["<Primary>0"], {
            let this = self.clone();
            move || {
                this.adjust_font_size(None);
            }
        });
        self.register_action(app, "next-tab", &["<Primary>Page_Down", "<Primary>Tab"], {
            let this = self.clone();
            move || {
                let n = this.notebook.n_pages();
                if n > 1 {
                    let cur = this.notebook.current_page().unwrap_or(0);
                    this.notebook.set_current_page(Some((cur + 1) % n));
                }
            }
        });
        self.register_action(
            app,
            "prev-tab",
            &["<Primary>Page_Up", "<Primary><Shift>Tab"],
            {
                let this = self.clone();
                move || {
                    let n = this.notebook.n_pages();
                    if n > 1 {
                        let cur = this.notebook.current_page().unwrap_or(0);
                        this.notebook.set_current_page(Some((cur + n - 1) % n));
                    }
                }
            },
        );
    }

    fn register_action<F: Fn() + 'static>(
        &self,
        app: &gtk4::Application,
        name: &str,
        accels: &[&str],
        handler: F,
    ) {
        let action = gio::SimpleAction::new(name, None);
        action.connect_activate(move |_, _| handler());
        self.window.add_action(&action);
        app.set_accels_for_action(&format!("win.{name}"), accels);
    }

    fn show_error(&self, title: &str, detail: &str) {
        let alert = gtk4::AlertDialog::builder()
            .modal(true)
            .message(title)
            .detail(detail)
            .buttons(["OK"])
            .default_button(0)
            .cancel_button(0)
            .build();
        alert.show(Some(&self.window));
        self.set_status(&format!("Error: {title}"));
    }
}

fn fs_canonicalize_or_clone(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}
