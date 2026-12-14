//! An application on a temporary home, and keys to press in it.

use std::sync::Arc;

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::{Application, Mode};
use crate::config::Config;
use crate::editor::Form;
use crate::store::Store;
use crate::targets::tests::RecordedSystem;
use crate::theme::Theme;

pub(crate) struct Fixture {
    pub(crate) home: tempfile::TempDir,
    pub(crate) application: Application,
    pub(crate) system: Arc<RecordedSystem>,
}

/// An application with `themes` open, its store and targets in a temporary
/// home, and every command recorded.
pub(crate) fn fixture(themes: Vec<Theme>) -> Fixture {
    let home = tempfile::tempdir().unwrap();
    let config = Config::defaults(home.path());
    let store = Store::new(&config.paths.store);
    let system = Arc::new(RecordedSystem::default());
    let application = Application::new(config, store, themes, system.clone());
    Fixture {
        home,
        application,
        system,
    }
}

/// Presses each character as a key: `\n` Enter, `\t` Tab, `\u{1b}` Esc and
/// `\u{8}` Backspace; capitals come with Shift.
pub(crate) fn press(application: &mut Application, keys: &str) {
    for character in keys.chars() {
        let code = match character {
            '\n' => KeyCode::Enter,
            '\t' => KeyCode::Tab,
            '\u{1b}' => KeyCode::Esc,
            '\u{8}' => KeyCode::Backspace,
            other => KeyCode::Char(other),
        };
        let modifiers = if character.is_ascii_uppercase() {
            KeyModifiers::SHIFT
        } else {
            KeyModifiers::NONE
        };
        application.handle_key(KeyEvent::new(code, modifiers));
    }
}

/// The form being typed into; panics when the application is not editing.
pub(crate) fn editing(application: &Application) -> &Form {
    match application.mode() {
        Mode::Edit(form) => form,
        other => panic!("not editing: {other:?}"),
    }
}
