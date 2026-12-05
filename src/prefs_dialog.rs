use crate::document::available_style_schemes;
use crate::encoding::TextEncoding;
use crate::preferences::{MAX_FONT_SIZE, MIN_FONT_SIZE, Preferences};
use gtk4::prelude::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

fn collect_font_families(
    widget: &impl IsA<gtk4::Widget>,
    monospace_only: bool,
    ensure_included: &str,
) -> Vec<String> {
    let mut names: Vec<String> = widget
        .pango_context()
        .list_families()
        .into_iter()
        .filter(|fam| !monospace_only || fam.is_monospace())
        .map(|fam| fam.name().to_string())
        .collect();

    names.sort_by_key(|a| a.to_lowercase());
    names.dedup();

    let mut result = Vec::with_capacity(names.len() + 4);
    let generics: &[&str] = if monospace_only {
        &["Monospace"]
    } else {
        &["Monospace", "Sans", "Serif"]
    };
    for &g in generics {
        if !names.iter().any(|n| n.eq_ignore_ascii_case(g)) {
            result.push(g.to_string());
        }
    }
    result.extend(names);

    if !ensure_included.is_empty()
        && !result
            .iter()
            .any(|n| n.eq_ignore_ascii_case(ensure_included))
    {
        result.insert(0, ensure_included.to_string());
    }

    result
}

fn find_case_insensitive(list: &[String], target: &str) -> u32 {
    list.iter()
        .position(|s| s.eq_ignore_ascii_case(target))
        .unwrap_or(0) as u32
}

pub fn show_preferences_dialog(
    parent: &gtk4::ApplicationWindow,
    prefs: Rc<RefCell<Preferences>>,
    on_change: Rc<dyn Fn(&Preferences)>,
) {
    let dialog = gtk4::Window::builder()
        .title("Preferences")
        .transient_for(parent)
        .modal(true)
        .default_width(540)
        .default_height(580)
        .resizable(true)
        .build();

    let root = gtk4::Box::new(gtk4::Orientation::Vertical, 12);
    root.set_margin_top(16);
    root.set_margin_bottom(16);
    root.set_margin_start(18);
    root.set_margin_end(18);

    let scroller = gtk4::ScrolledWindow::builder()
        .vexpand(true)
        .hscrollbar_policy(gtk4::PolicyType::Never)
        .build();

    let content = gtk4::Box::new(gtk4::Orientation::Vertical, 14);
    content.set_margin_end(6);

    let updating = Rc::new(Cell::new(false));

    // === Typography / Font Section ===
    let font_heading = gtk4::Label::new(Some("Font"));
    font_heading.set_halign(gtk4::Align::Start);
    font_heading.add_css_class("heading");
    content.append(&font_heading);

    let font_grid = gtk4::Grid::builder()
        .column_spacing(14)
        .row_spacing(10)
        .build();

    let family_label = gtk4::Label::new(Some("Font family"));
    family_label.set_halign(gtk4::Align::Start);

    let initial_family = prefs.borrow().font_family.clone();
    let initial_families = collect_font_families(&dialog, false, &initial_family);
    let families_state = Rc::new(RefCell::new(initial_families));

    let str_list = gtk4::StringList::new(
        &families_state
            .borrow()
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>(),
    );
    let expr = gtk4::PropertyExpression::new(
        gtk4::StringObject::static_type(),
        gtk4::Expression::NONE,
        "string",
    );
    let family_dropdown = gtk4::DropDown::new(Some(str_list), Some(expr));
    family_dropdown.set_enable_search(true);
    family_dropdown.set_hexpand(true);
    family_dropdown.set_selected(find_case_insensitive(
        &families_state.borrow(),
        &initial_family,
    ));

    let mono_only_check = gtk4::CheckButton::with_label("Show monospace fonts only");

    let size_label = gtk4::Label::new(Some("Font size (pt)"));
    size_label.set_halign(gtk4::Align::Start);

    let size_box = gtk4::Box::new(gtk4::Orientation::Horizontal, 10);
    let size_adj = gtk4::Adjustment::new(
        prefs.borrow().font_size,
        MIN_FONT_SIZE,
        MAX_FONT_SIZE,
        1.0,
        2.0,
        0.0,
    );
    let size_scale = gtk4::Scale::new(gtk4::Orientation::Horizontal, Some(&size_adj));
    size_scale.set_hexpand(true);
    size_scale.set_draw_value(false);

    let size_spin = gtk4::SpinButton::new(Some(&size_adj), 1.0, 1);
    size_spin.set_numeric(true);
    size_box.append(&size_scale);
    size_box.append(&size_spin);

    font_grid.attach(&family_label, 0, 0, 1, 1);
    font_grid.attach(&family_dropdown, 1, 0, 1, 1);
    font_grid.attach(&mono_only_check, 1, 1, 1, 1);
    font_grid.attach(&size_label, 0, 2, 1, 1);
    font_grid.attach(&size_box, 1, 2, 1, 1);
    content.append(&font_grid);

    // Live font preview
    let preview_frame = gtk4::Frame::new(Some("Preview"));
    let preview_label = gtk4::Label::new(Some(
        "fn main() {\n    println!(\"Hello, UTF-8! 0123456789\");\n}",
    ));
    preview_label.add_css_class("font-preview");
    preview_label.set_halign(gtk4::Align::Start);
    preview_label.set_selectable(true);
    preview_label.set_margin_top(8);
    preview_label.set_margin_bottom(8);
    preview_label.set_margin_start(10);
    preview_label.set_margin_end(10);
    preview_frame.set_child(Some(&preview_label));
    content.append(&preview_frame);

    content.append(&gtk4::Separator::new(gtk4::Orientation::Horizontal));

    // === Appearance & Syntax Section ===
    let editor_heading = gtk4::Label::new(Some("Editor & Defaults"));
    editor_heading.set_halign(gtk4::Align::Start);
    editor_heading.add_css_class("heading");
    content.append(&editor_heading);

    let editor_grid = gtk4::Grid::builder()
        .column_spacing(14)
        .row_spacing(10)
        .build();

    // Color scheme
    let scheme_label = gtk4::Label::new(Some("Color scheme"));
    scheme_label.set_halign(gtk4::Align::Start);
    let schemes = available_style_schemes();
    let scheme_names: Vec<&str> = schemes.iter().map(|(_, name)| name.as_str()).collect();
    let scheme_dropdown = gtk4::DropDown::from_strings(&scheme_names);
    scheme_dropdown.set_hexpand(true);
    if let Some(pos) = schemes
        .iter()
        .position(|(id, _)| id == &prefs.borrow().color_scheme)
    {
        scheme_dropdown.set_selected(pos as u32);
    }
    let schemes_rc = Rc::new(schemes);

    // Default encoding
    let enc_label = gtk4::Label::new(Some("Default encoding"));
    enc_label.set_halign(gtk4::Align::Start);
    let enc_names: Vec<&str> = TextEncoding::ALL.iter().map(|e| e.display_name()).collect();
    let enc_dropdown = gtk4::DropDown::from_strings(&enc_names);
    enc_dropdown.set_hexpand(true);
    if let Some(pos) = TextEncoding::ALL
        .iter()
        .position(|e| *e == prefs.borrow().default_encoding)
    {
        enc_dropdown.set_selected(pos as u32);
    }

    // Tab width
    let tab_label = gtk4::Label::new(Some("Tab width"));
    tab_label.set_halign(gtk4::Align::Start);
    let tab_spin = gtk4::SpinButton::with_range(1.0, 16.0, 1.0);
    tab_spin.set_value(prefs.borrow().tab_width as f64);
    tab_spin.set_halign(gtk4::Align::Start);

    // Switches
    let line_num_label = gtk4::Label::new(Some("Show line numbers"));
    line_num_label.set_halign(gtk4::Align::Start);
    let line_num_switch = gtk4::Switch::new();
    line_num_switch.set_active(prefs.borrow().show_line_numbers);
    line_num_switch.set_halign(gtk4::Align::Start);

    let highlight_line_label = gtk4::Label::new(Some("Highlight current line"));
    highlight_line_label.set_halign(gtk4::Align::Start);
    let highlight_line_switch = gtk4::Switch::new();
    highlight_line_switch.set_active(prefs.borrow().highlight_current_line);
    highlight_line_switch.set_halign(gtk4::Align::Start);

    let wrap_label = gtk4::Label::new(Some("Word wrap"));
    wrap_label.set_halign(gtk4::Align::Start);
    let wrap_switch = gtk4::Switch::new();
    wrap_switch.set_active(prefs.borrow().word_wrap);
    wrap_switch.set_halign(gtk4::Align::Start);

    let spaces_label = gtk4::Label::new(Some("Insert spaces instead of tabs"));
    spaces_label.set_halign(gtk4::Align::Start);
    let spaces_switch = gtk4::Switch::new();
    spaces_switch.set_active(prefs.borrow().insert_spaces);
    spaces_switch.set_halign(gtk4::Align::Start);

    let restore_label = gtk4::Label::new(Some("Restore open tabs on startup"));
    restore_label.set_halign(gtk4::Align::Start);
    let restore_switch = gtk4::Switch::new();
    restore_switch.set_active(prefs.borrow().restore_tabs_on_startup);
    restore_switch.set_halign(gtk4::Align::Start);

    editor_grid.attach(&scheme_label, 0, 0, 1, 1);
    editor_grid.attach(&scheme_dropdown, 1, 0, 1, 1);
    editor_grid.attach(&enc_label, 0, 1, 1, 1);
    editor_grid.attach(&enc_dropdown, 1, 1, 1, 1);
    editor_grid.attach(&tab_label, 0, 2, 1, 1);
    editor_grid.attach(&tab_spin, 1, 2, 1, 1);
    editor_grid.attach(&line_num_label, 0, 3, 1, 1);
    editor_grid.attach(&line_num_switch, 1, 3, 1, 1);
    editor_grid.attach(&highlight_line_label, 0, 4, 1, 1);
    editor_grid.attach(&highlight_line_switch, 1, 4, 1, 1);
    editor_grid.attach(&wrap_label, 0, 5, 1, 1);
    editor_grid.attach(&wrap_switch, 1, 5, 1, 1);
    editor_grid.attach(&spaces_label, 0, 6, 1, 1);
    editor_grid.attach(&spaces_switch, 1, 6, 1, 1);
    editor_grid.attach(&restore_label, 0, 7, 1, 1);
    editor_grid.attach(&restore_switch, 1, 7, 1, 1);
    content.append(&editor_grid);

    scroller.set_child(Some(&content));
    root.append(&scroller);

    // === Signals ===
    {
        let dialog_weak = dialog.downgrade();
        let family_dropdown = family_dropdown.clone();
        let families_state = families_state.clone();
        let prefs = prefs.clone();
        let updating = updating.clone();
        mono_only_check.connect_toggled(move |check| {
            let Some(dlg) = dialog_weak.upgrade() else {
                return;
            };
            updating.set(true);
            let current = prefs.borrow().font_family.clone();
            let list = collect_font_families(&dlg, check.is_active(), &current);
            let model = gtk4::StringList::new(&list.iter().map(String::as_str).collect::<Vec<_>>());
            let idx = find_case_insensitive(&list, &current);
            *families_state.borrow_mut() = list;
            family_dropdown.set_model(Some(&model));
            family_dropdown.set_selected(idx);
            updating.set(false);
        });
    }

    {
        let prefs = prefs.clone();
        let on_change = on_change.clone();
        let families_state = families_state.clone();
        let updating = updating.clone();
        family_dropdown.connect_selected_notify(move |dd| {
            if updating.get() {
                return;
            }
            let idx = dd.selected() as usize;
            let family = families_state.borrow().get(idx).cloned();
            if let Some(fam) = family {
                {
                    let mut p = prefs.borrow_mut();
                    if p.font_family == fam {
                        return;
                    }
                    p.font_family = fam;
                }
                on_change(&prefs.borrow());
            }
        });
    }

    {
        let prefs = prefs.clone();
        let on_change = on_change.clone();
        let updating = updating.clone();
        size_adj.connect_value_changed(move |adj| {
            if updating.get() {
                return;
            }
            let val = (adj.value() * 2.0).round() / 2.0;
            {
                let mut p = prefs.borrow_mut();
                if (p.font_size - val).abs() < 0.01 {
                    return;
                }
                p.font_size = val;
            }
            on_change(&prefs.borrow());
        });
    }

    {
        let prefs = prefs.clone();
        let on_change = on_change.clone();
        let schemes_rc = schemes_rc.clone();
        let updating = updating.clone();
        scheme_dropdown.connect_selected_notify(move |dd| {
            if updating.get() {
                return;
            }
            if let Some((id, _)) = schemes_rc.get(dd.selected() as usize) {
                prefs.borrow_mut().color_scheme = id.clone();
                on_change(&prefs.borrow());
            }
        });
    }

    {
        let prefs = prefs.clone();
        let on_change = on_change.clone();
        let updating = updating.clone();
        enc_dropdown.connect_selected_notify(move |dd| {
            if updating.get() {
                return;
            }
            if let Some(&enc) = TextEncoding::ALL.get(dd.selected() as usize) {
                prefs.borrow_mut().default_encoding = enc;
                on_change(&prefs.borrow());
            }
        });
    }

    {
        let prefs = prefs.clone();
        let on_change = on_change.clone();
        let updating = updating.clone();
        tab_spin.connect_value_changed(move |spin| {
            if updating.get() {
                return;
            }
            prefs.borrow_mut().tab_width = spin.value_as_int().clamp(1, 16) as u32;
            on_change(&prefs.borrow());
        });
    }

    {
        let prefs = prefs.clone();
        let on_change = on_change.clone();
        let updating = updating.clone();
        line_num_switch.connect_state_set(move |_, active| {
            if !updating.get() {
                prefs.borrow_mut().show_line_numbers = active;
                on_change(&prefs.borrow());
            }
            gtk4::glib::Propagation::Proceed
        });
    }

    {
        let prefs = prefs.clone();
        let on_change = on_change.clone();
        let updating = updating.clone();
        highlight_line_switch.connect_state_set(move |_, active| {
            if !updating.get() {
                prefs.borrow_mut().highlight_current_line = active;
                on_change(&prefs.borrow());
            }
            gtk4::glib::Propagation::Proceed
        });
    }

    {
        let prefs = prefs.clone();
        let on_change = on_change.clone();
        let updating = updating.clone();
        wrap_switch.connect_state_set(move |_, active| {
            if !updating.get() {
                prefs.borrow_mut().word_wrap = active;
                on_change(&prefs.borrow());
            }
            gtk4::glib::Propagation::Proceed
        });
    }

    {
        let prefs = prefs.clone();
        let on_change = on_change.clone();
        let updating = updating.clone();
        spaces_switch.connect_state_set(move |_, active| {
            if !updating.get() {
                prefs.borrow_mut().insert_spaces = active;
                on_change(&prefs.borrow());
            }
            gtk4::glib::Propagation::Proceed
        });
    }

    {
        let prefs = prefs.clone();
        let on_change = on_change.clone();
        let updating = updating.clone();
        restore_switch.connect_state_set(move |_, active| {
            if !updating.get() {
                prefs.borrow_mut().restore_tabs_on_startup = active;
                on_change(&prefs.borrow());
            }
            gtk4::glib::Propagation::Proceed
        });
    }

    // === Bottom Action Row ===
    let footer = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
    let reset_btn = gtk4::Button::with_label("Reset Defaults");
    let spacer = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
    spacer.set_hexpand(true);
    let close_btn = gtk4::Button::with_label("Close");
    close_btn.add_css_class("suggested-action");

    footer.append(&reset_btn);
    footer.append(&spacer);
    footer.append(&close_btn);
    root.append(&footer);

    {
        let prefs = prefs.clone();
        let on_change = on_change.clone();
        let updating = updating.clone();
        let families_state = families_state.clone();
        let schemes_rc = schemes_rc.clone();
        reset_btn.connect_clicked(move |_| {
            let defaults = Preferences::default();
            updating.set(true);
            *prefs.borrow_mut() = defaults.clone();
            family_dropdown.set_selected(find_case_insensitive(
                &families_state.borrow(),
                &defaults.font_family,
            ));
            size_adj.set_value(defaults.font_size);
            if let Some(pos) = schemes_rc
                .iter()
                .position(|(id, _)| id == &defaults.color_scheme)
            {
                scheme_dropdown.set_selected(pos as u32);
            }
            if let Some(pos) = TextEncoding::ALL
                .iter()
                .position(|e| *e == defaults.default_encoding)
            {
                enc_dropdown.set_selected(pos as u32);
            }
            tab_spin.set_value(defaults.tab_width as f64);
            line_num_switch.set_active(defaults.show_line_numbers);
            highlight_line_switch.set_active(defaults.highlight_current_line);
            wrap_switch.set_active(defaults.word_wrap);
            spaces_switch.set_active(defaults.insert_spaces);
            restore_switch.set_active(defaults.restore_tabs_on_startup);
            updating.set(false);
            on_change(&prefs.borrow());
        });
    }

    {
        let dlg = dialog.clone();
        close_btn.connect_clicked(move |_| {
            dlg.close();
        });
    }

    // Close dialog on Escape
    let key_ctrl = gtk4::EventControllerKey::new();
    {
        let dlg = dialog.clone();
        key_ctrl.connect_key_pressed(move |_, key, _, _| {
            if key == gtk4::gdk::Key::Escape {
                dlg.close();
                return gtk4::glib::Propagation::Stop;
            }
            gtk4::glib::Propagation::Proceed
        });
    }
    dialog.add_controller(key_ctrl);

    dialog.set_child(Some(&root));
    dialog.present();
}
