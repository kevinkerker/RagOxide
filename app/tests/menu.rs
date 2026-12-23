//! The menu of the app on macOS (O53-mac), checked on its layout without a window: the
//! app menu with “About” and “Quit”, “Edit” with the editing actions of the web view, and
//! the texts of `i18n.json` in both languages.

use kb_core::UiLanguage;
use ragoxide_app::menu::{APP_NAME, Entry, Role, layout};

fn texts(language: &str) -> serde_json::Value {
    let all: serde_json::Value =
        serde_json::from_str(include_str!("../src/i18n.json")).expect("i18n.json");
    all[language].clone()
}

#[test]
fn the_menu_has_about_quit_and_the_editing_actions() {
    let menu = layout(UiLanguage::German);
    let roles: Vec<Role> = menu.iter().map(|submenu| submenu.role).collect();
    assert_eq!(roles, [Role::App, Role::Edit, Role::Window]);

    let app = &menu[0];
    assert_eq!(app.title, APP_NAME);
    let entries: Vec<Entry> = app.entries.iter().map(|(entry, _)| *entry).collect();
    assert_eq!(entries.first(), Some(&Entry::About));
    assert_eq!(entries.last(), Some(&Entry::Quit));

    let edit: Vec<Entry> = menu[1].entries.iter().map(|(entry, _)| *entry).collect();
    for needed in [
        Entry::Undo,
        Entry::Redo,
        Entry::Cut,
        Entry::Copy,
        Entry::Paste,
        Entry::SelectAll,
    ] {
        assert!(edit.contains(&needed), "{needed:?} missing in Edit");
    }
    let window: Vec<Entry> = menu[2].entries.iter().map(|(entry, _)| *entry).collect();
    assert!(window.contains(&Entry::CloseWindow));
}

#[test]
fn every_text_of_the_menu_comes_from_i18n_in_its_language() {
    for (language, name) in [(UiLanguage::German, "de"), (UiLanguage::English, "en")] {
        let texts = texts(name);
        for submenu in layout(language) {
            match submenu.role {
                Role::App => assert_eq!(submenu.title, APP_NAME),
                Role::Edit => assert_eq!(submenu.title, texts["menu_edit"].as_str().unwrap()),
                Role::Window => {
                    assert_eq!(submenu.title, texts["menu_window"].as_str().unwrap());
                }
            }
            for (entry, label) in &submenu.entries {
                match entry.text_key() {
                    Some(key) => assert_eq!(
                        Some(label.as_str()),
                        texts[key].as_str(),
                        "{name}: {key} must be in i18n.json"
                    ),
                    None => assert!(label.is_empty()),
                }
            }
        }
    }
    // The two languages differ, so the language of the settings shows.
    assert_ne!(
        layout(UiLanguage::German)[1].title,
        layout(UiLanguage::English)[1].title
    );
    assert_eq!(texts("de")["menu_quit"], "RagOxide beenden");
    assert_eq!(texts("en")["menu_copy"], "Copy");
}
