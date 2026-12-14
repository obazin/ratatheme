//! What each key does in normal mode, and the hints the key bar shows for
//! every mode. One table holds both, so a binding and its hint never drift.

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::Mode;
use crate::preview::PreviewKind;

/// What a key asks the application to do in normal mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Quit,
    SelectNextColour,
    SelectPreviousColour,
    SelectFirstColour,
    SelectLastColour,
    Lower { large: bool },
    Raise { large: bool },
    NextChannel,
    PreviousChannel,
    EditHex,
    EditChannel,
    NextTheme,
    PreviousTheme,
    ShowPreview(PreviewKind),
    Derive,
    Undo,
    Save,
    SaveAndSync,
    NewTheme,
}

/// The keys of one entry in the key bar, and what they do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hint {
    pub keys: &'static str,
    pub description: &'static str,
}

/// Keys that share a hint, each with its action.
struct Binding {
    hint: Hint,
    keys: &'static [(KeyCode, Action)],
}

const fn hint(keys: &'static str, description: &'static str) -> Hint {
    Hint { keys, description }
}

const SMALL: bool = false;
const LARGE: bool = true;

const NORMAL: [Binding; 12] = [
    Binding {
        hint: hint("j/k", "colour"),
        keys: &[
            (KeyCode::Char('j'), Action::SelectNextColour),
            (KeyCode::Down, Action::SelectNextColour),
            (KeyCode::Char('k'), Action::SelectPreviousColour),
            (KeyCode::Up, Action::SelectPreviousColour),
            (KeyCode::Char('g'), Action::SelectFirstColour),
            (KeyCode::Home, Action::SelectFirstColour),
            (KeyCode::Char('G'), Action::SelectLastColour),
            (KeyCode::End, Action::SelectLastColour),
        ],
    },
    Binding {
        hint: hint("h/l H/L", "adjust"),
        keys: &[
            (KeyCode::Char('h'), Action::Lower { large: SMALL }),
            (KeyCode::Left, Action::Lower { large: SMALL }),
            (KeyCode::Char('l'), Action::Raise { large: SMALL }),
            (KeyCode::Right, Action::Raise { large: SMALL }),
            (KeyCode::Char('H'), Action::Lower { large: LARGE }),
            (KeyCode::Char('L'), Action::Raise { large: LARGE }),
        ],
    },
    Binding {
        hint: hint("tab", "L/C/H"),
        keys: &[
            (KeyCode::Tab, Action::NextChannel),
            (KeyCode::BackTab, Action::PreviousChannel),
        ],
    },
    Binding {
        hint: hint("⏎ e", "edit"),
        keys: &[
            (KeyCode::Enter, Action::EditHex),
            (KeyCode::Char('#'), Action::EditHex),
            (KeyCode::Char('e'), Action::EditChannel),
        ],
    },
    Binding {
        hint: hint("[ ]", "theme"),
        keys: &[
            (KeyCode::Char(']'), Action::NextTheme),
            (KeyCode::Char('['), Action::PreviousTheme),
        ],
    },
    Binding {
        hint: hint("1-3", "preview"),
        keys: &[
            (KeyCode::Char('1'), Action::ShowPreview(PreviewKind::Rust)),
            (
                KeyCode::Char('2'),
                Action::ShowPreview(PreviewKind::Markdown),
            ),
            (
                KeyCode::Char('3'),
                Action::ShowPreview(PreviewKind::Listing),
            ),
        ],
    },
    Binding {
        hint: hint("D", "derive"),
        keys: &[(KeyCode::Char('D'), Action::Derive)],
    },
    Binding {
        hint: hint("u", "undo"),
        keys: &[(KeyCode::Char('u'), Action::Undo)],
    },
    Binding {
        hint: hint("w", "save"),
        keys: &[(KeyCode::Char('w'), Action::Save)],
    },
    Binding {
        hint: hint("s", "sync"),
        keys: &[(KeyCode::Char('s'), Action::SaveAndSync)],
    },
    Binding {
        hint: hint("n", "new"),
        keys: &[(KeyCode::Char('n'), Action::NewTheme)],
    },
    Binding {
        hint: hint("q", "quit"),
        keys: &[
            (KeyCode::Char('q'), Action::Quit),
            (KeyCode::Esc, Action::Quit),
        ],
    },
];

/// The typing modes' keys, which their handlers read directly.
const EDIT: [Hint; 4] = [
    hint("tab ↓", "next field"),
    hint("shift-tab ↑", "previous field"),
    hint("enter", "apply"),
    hint("esc", "cancel"),
];
const NEW_THEME: [Hint; 2] = [hint("enter", "create"), hint("esc", "cancel")];
const CONFIRM_QUIT: [Hint; 2] = [hint("q", "quit anyway"), hint("any key", "stay")];

/// The action a key asks for in normal mode. Shift with an arrow takes a
/// large step, as `H` and `L` do.
pub fn action(key: KeyEvent) -> Option<Action> {
    let action = NORMAL
        .iter()
        .flat_map(|binding| binding.keys)
        .find(|(code, _)| *code == key.code)
        .map(|(_, action)| *action)?;
    let shifted = key.modifiers.contains(KeyModifiers::SHIFT);
    Some(match action {
        Action::Lower { .. } if shifted => Action::Lower { large: LARGE },
        Action::Raise { .. } if shifted => Action::Raise { large: LARGE },
        other => other,
    })
}

/// The key bar's entries in `mode`.
pub fn hints(mode: &Mode) -> Vec<Hint> {
    match mode {
        Mode::Normal => NORMAL.iter().map(|binding| binding.hint).collect(),
        Mode::Edit(_) => EDIT.to_vec(),
        Mode::NewTheme(_) => NEW_THEME.to_vec(),
        Mode::ConfirmQuit => CONFIRM_QUIT.to_vec(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shift_makes_an_arrow_step_large() {
        let left = |modifiers| action(KeyEvent::new(KeyCode::Left, modifiers));
        assert_eq!(
            left(KeyModifiers::NONE),
            Some(Action::Lower { large: SMALL })
        );
        assert_eq!(
            left(KeyModifiers::SHIFT),
            Some(Action::Lower { large: LARGE })
        );
        assert_eq!(
            action(KeyEvent::new(KeyCode::F(1), KeyModifiers::NONE)),
            None
        );
    }

    #[test]
    fn no_key_is_bound_twice() {
        let codes: Vec<KeyCode> = NORMAL
            .iter()
            .flat_map(|binding| binding.keys)
            .map(|(code, _)| *code)
            .collect();
        for (index, code) in codes.iter().enumerate() {
            assert!(!codes[index + 1..].contains(code), "{code:?}");
        }
    }
}
