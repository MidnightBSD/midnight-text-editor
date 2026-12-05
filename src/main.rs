mod document;
mod encoding;
mod preferences;
mod prefs_dialog;
mod session;
mod window;

use gtk4::gio;
use gtk4::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;
use window::EditorWindow;

const APP_ID: &str = "org.midnight.TextEditor";

fn main() -> gtk4::glib::ExitCode {
    let app = gtk4::Application::builder()
        .application_id(APP_ID)
        .flags(gio::ApplicationFlags::HANDLES_OPEN)
        .build();

    let editor_cell: Rc<RefCell<Option<EditorWindow>>> = Rc::new(RefCell::new(None));

    {
        let editor_cell = editor_cell.clone();
        app.connect_activate(move |app| {
            let mut slot = editor_cell.borrow_mut();
            let editor = slot.get_or_insert_with(|| EditorWindow::new(app));
            editor.present();
        });
    }

    {
        let editor_cell = editor_cell.clone();
        app.connect_open(move |app, files, _hint| {
            let mut slot = editor_cell.borrow_mut();
            let editor = slot.get_or_insert_with(|| EditorWindow::new(app));
            for file in files {
                if let Some(path) = file.path() {
                    editor.open_path(&path, None);
                }
            }
            editor.present();
        });
    }

    app.run()
}
