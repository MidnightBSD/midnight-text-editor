# Midnight Text Editor

A native desktop text editor written in Rust using GTK 4, GtkSourceView 5, and `encoding_rs`.

## Features

- **UTF-8 by default with multi-encoding support**: Opens and saves UTF-8 by default, detects BOMs (`UTF-8 BOM`, `UTF-16 LE`, `UTF-16 BE`), and supports 15 encodings (`UTF-8`, `UTF-8 with BOM`, `UTF-16 LE`, `UTF-16 BE`, `Windows-1252`, `ISO-8859-1`, `ISO-8859-15`, `ISO-8859-2`, `Windows-1251`, `KOI8-R`, `Shift_JIS`, `EUC-JP`, `GBK`, `Big5`, `EUC-KR`). Click the encoding indicator in the status bar to switch save encoding or reopen an existing file with another encoding.
- **Syntax highlighting**: Automatic language detection plus a searchable language switcher in the status bar covering common languages (Rust, C, C++, Python, JavaScript, TypeScript, HTML, CSS, JSON, TOML, YAML, Markdown, Shell, SQL, Go, Java, XML, Makefile, Dockerfile, and 100+ more) along with multiple color schemes.
- **Line numbers in the left gutter**: Enabled by default alongside current-line highlighting and bracket matching.
- **Toolbar controls**: Dedicated **New**, **Open**, **Save**, **Save As**, **Copy**, **Paste**, **Cut**, **Undo**, **Redo**, **Find**, and **Preferences** buttons.
- **Multiple tabs**: Scrollable, drag-reorderable document tabs with close buttons, unsaved-change indicators (`•`), and confirmation prompts when closing modified tabs.
- **Session & tab restoration**: Automatically remembers open tabs (including unsaved/modified drafts, cursor positions, encodings, syntax overrides, active tab, and window dimensions) and restores them when reopened.
- **Font & editor preferences**: Preferences dialog (`Ctrl+,`) with searchable system font family selection (plus optional monospace-only filter), adjustable font size with slider/spinner and live preview, color scheme, default encoding, tab width, word wrap, and line number settings.

## Building & Running

Requires GTK 4 and GtkSourceView 5 development libraries (`gtk4`, `gtksourceview-5`).

```sh
cargo run
```

You can also pass files on the command line:

```sh
cargo run -- src/main.rs Cargo.toml
```

Run tests:

```sh
cargo test
```

## Installing Desktop Entry & Icon

Build and install the release binary, custom SVG icon, and freedesktop `.desktop` file so Midnight Text Editor appears in desktop environment application menus:

```sh
cargo build --release
mkdir -p ~/.local/bin ~/.local/share/applications ~/.local/share/icons/hicolor/scalable/apps
install -m 755 target/release/midnight-text-editor ~/.local/bin/midnight-text-editor
install -m 644 data/org.midnight.TextEditor.desktop ~/.local/share/applications/org.midnight.TextEditor.desktop
install -m 644 data/icons/hicolor/scalable/apps/org.midnight.TextEditor.svg ~/.local/share/icons/hicolor/scalable/apps/org.midnight.TextEditor.svg
update-desktop-database ~/.local/share/applications 2>/dev/null || true
gtk4-update-icon-cache -f -t ~/.local/share/icons/hicolor 2>/dev/null || true
```

For a system-wide installation (e.g., on MidnightBSD / FreeBSD / Linux):

```sh
install -m 755 target/release/midnight-text-editor /usr/local/bin/midnight-text-editor
install -m 644 data/org.midnight.TextEditor.desktop /usr/local/share/applications/org.midnight.TextEditor.desktop
install -m 644 data/icons/hicolor/scalable/apps/org.midnight.TextEditor.svg /usr/local/share/icons/hicolor/scalable/apps/org.midnight.TextEditor.svg
update-desktop-database /usr/local/share/applications 2>/dev/null || true
gtk4-update-icon-cache -f -t /usr/local/share/icons/hicolor 2>/dev/null || true
```

## Keyboard Shortcuts

| Shortcut | Action |
| --- | --- |
| `Ctrl+N` | New tab |
| `Ctrl+O` | Open file(s) |
| `Ctrl+S` | Save |
| `Ctrl+Shift+S` | Save As |
| `Ctrl+W` | Close active tab |
| `Ctrl+C` / `Ctrl+V` / `Ctrl+X` | Copy / Paste / Cut |
| `Ctrl+Z` / `Ctrl+Shift+Z` | Undo / Redo |
| `Ctrl+F` | Toggle Find & Replace bar |
| `Ctrl+,` | Open Preferences |
| `Ctrl++` / `Ctrl+-` / `Ctrl+0` | Increase / decrease / reset font size |
| `Ctrl+Tab` / `Ctrl+Shift+Tab` | Next / previous tab |

## License

Licensed under the [BSD 2-Clause License](LICENSE).
