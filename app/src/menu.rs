//! The menu of the app on macOS (O53-mac): the app menu with “About”, “Hide” and “Quit”
//! (⌘Q), “Edit” with the editing actions of the web view, and “Window”.
//!
//! All entries are the predefined items of macOS: the editing entries send the standard
//! actions (`copy:`, `paste:`, `selectAll:` …) to the focused web view, which is what makes
//! ⌘C, ⌘V, ⌘X, ⌘A and ⌘Z work in input fields and selected text; “Quit” ends the app the
//! same way as the Dock, logging out and closing the last window (F-O9-mac, ADR 0310).
//! The texts come from `i18n.json` in the language of the settings, before the settings
//! are readable in the language of the system. Windows gets no menu bar.

use kb_core::UiLanguage;

use crate::start_error::text;

/// The title of the app menu; macOS shows the name of the bundle there.
pub const APP_NAME: &str = "RagOxide";

/// An entry of the menu, each a predefined item of macOS.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Entry {
    /// About the app (name and version).
    About,
    /// The services of macOS.
    Services,
    /// Hide the app (⌘H).
    Hide,
    /// Hide the other apps (⌥⌘H).
    HideOthers,
    /// Show all apps.
    ShowAll,
    /// Quit the app (⌘Q).
    Quit,
    /// Undo (⌘Z).
    Undo,
    /// Redo (⇧⌘Z).
    Redo,
    /// Cut (⌘X).
    Cut,
    /// Copy (⌘C).
    Copy,
    /// Paste (⌘V).
    Paste,
    /// Select all (⌘A).
    SelectAll,
    /// Minimize the window into the Dock (⌘M).
    Minimize,
    /// Zoom the window.
    Zoom,
    /// Close the window (⌘W); closing the last one ends the app (ADR 0310).
    CloseWindow,
    /// A line between groups.
    Separator,
}

impl Entry {
    /// Key of the text in `i18n.json`; `None` for a separator.
    pub fn text_key(self) -> Option<&'static str> {
        Some(match self {
            Entry::About => "menu_about",
            Entry::Services => "menu_services",
            Entry::Hide => "menu_hide",
            Entry::HideOthers => "menu_hide_others",
            Entry::ShowAll => "menu_show_all",
            Entry::Quit => "menu_quit",
            Entry::Undo => "menu_undo",
            Entry::Redo => "menu_redo",
            Entry::Cut => "menu_cut",
            Entry::Copy => "menu_copy",
            Entry::Paste => "menu_paste",
            Entry::SelectAll => "menu_select_all",
            Entry::Minimize => "menu_minimize",
            Entry::Zoom => "menu_zoom",
            Entry::CloseWindow => "menu_close_window",
            Entry::Separator => return None,
        })
    }
}

/// Which submenu: the window menu is the one macOS lists the windows in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// The app menu (first menu, titled with the name of the app).
    App,
    /// “Edit”.
    Edit,
    /// “Window”.
    Window,
}

/// A submenu with its title and entries (entry, text).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Submenu {
    /// Which submenu.
    pub role: Role,
    /// Its title.
    pub title: String,
    /// Its entries with their texts (empty for a separator).
    pub entries: Vec<(Entry, String)>,
}

/// The menu in `language`, without Tauri types so that it is testable everywhere.
pub fn layout(language: UiLanguage) -> Vec<Submenu> {
    use Entry::*;
    let submenu = |role, title: String, entries: &[Entry]| Submenu {
        role,
        title,
        entries: entries
            .iter()
            .map(|&entry| {
                let label = entry
                    .text_key()
                    .map_or_else(String::new, |key| text(language, key));
                (entry, label)
            })
            .collect(),
    };
    vec![
        submenu(
            Role::App,
            APP_NAME.to_owned(),
            &[
                About, Separator, Services, Separator, Hide, HideOthers, ShowAll, Separator, Quit,
            ],
        ),
        submenu(
            Role::Edit,
            text(language, "menu_edit"),
            &[Undo, Redo, Separator, Cut, Copy, Paste, SelectAll],
        ),
        submenu(
            Role::Window,
            text(language, "menu_window"),
            &[Minimize, Zoom, Separator, CloseWindow],
        ),
    ]
}

/// The language of the menu shown now, so that it is only built again when the language
/// changes (Tauri state).
#[derive(Default)]
pub struct Shown(std::sync::Mutex<Option<UiLanguage>>);

/// Shows the menu in `language` (macOS; elsewhere nothing). Called at the start with the
/// language of the system, when the backend is ready and when the settings change.
pub fn apply<R: tauri::Runtime>(app: &tauri::AppHandle<R>, language: UiLanguage) {
    #[cfg(target_os = "macos")]
    macos::apply(app, language);
    #[cfg(not(target_os = "macos"))]
    let _ = (app, language);
}

#[cfg(target_os = "macos")]
mod macos {
    use std::sync::PoisonError;

    use kb_core::UiLanguage;
    use tauri::menu::{AboutMetadata, Menu, PredefinedMenuItem, Submenu, WINDOW_SUBMENU_ID};
    use tauri::{AppHandle, Manager, Runtime};

    use super::{Entry, Role, Shown, layout};

    pub fn apply<R: Runtime>(app: &AppHandle<R>, language: UiLanguage) {
        let Some(shown) = app.try_state::<Shown>() else {
            return;
        };
        let mut shown = shown.0.lock().unwrap_or_else(PoisonError::into_inner);
        if *shown == Some(language) {
            return;
        }
        match build(app, language).and_then(|menu| app.set_menu(menu)) {
            Ok(_) => *shown = Some(language),
            Err(error) => crate::log::event(&format!("cannot set the menu: {error}")),
        }
    }

    fn build<R: Runtime>(app: &AppHandle<R>, language: UiLanguage) -> tauri::Result<Menu<R>> {
        let menu = Menu::new(app)?;
        for part in layout(language) {
            let submenu = match part.role {
                Role::Window => Submenu::with_id(app, WINDOW_SUBMENU_ID, &part.title, true)?,
                Role::App | Role::Edit => Submenu::new(app, &part.title, true)?,
            };
            for (entry, label) in &part.entries {
                submenu.append(&item(app, *entry, label)?)?;
            }
            menu.append(&submenu)?;
        }
        Ok(menu)
    }

    fn item<R: Runtime>(
        app: &AppHandle<R>,
        entry: Entry,
        label: &str,
    ) -> tauri::Result<PredefinedMenuItem<R>> {
        let text = Some(label);
        match entry {
            Entry::About => {
                let package = app.package_info();
                let metadata = AboutMetadata {
                    name: Some(package.name.clone()),
                    version: Some(package.version.to_string()),
                    ..AboutMetadata::default()
                };
                PredefinedMenuItem::about(app, text, Some(metadata))
            }
            Entry::Services => PredefinedMenuItem::services(app, text),
            Entry::Hide => PredefinedMenuItem::hide(app, text),
            Entry::HideOthers => PredefinedMenuItem::hide_others(app, text),
            Entry::ShowAll => PredefinedMenuItem::show_all(app, text),
            Entry::Quit => PredefinedMenuItem::quit(app, text),
            Entry::Undo => PredefinedMenuItem::undo(app, text),
            Entry::Redo => PredefinedMenuItem::redo(app, text),
            Entry::Cut => PredefinedMenuItem::cut(app, text),
            Entry::Copy => PredefinedMenuItem::copy(app, text),
            Entry::Paste => PredefinedMenuItem::paste(app, text),
            Entry::SelectAll => PredefinedMenuItem::select_all(app, text),
            Entry::Minimize => PredefinedMenuItem::minimize(app, text),
            Entry::Zoom => PredefinedMenuItem::maximize(app, text),
            Entry::CloseWindow => PredefinedMenuItem::close_window(app, text),
            Entry::Separator => PredefinedMenuItem::separator(app),
        }
    }
}
