//! A theme open in the editor: as last saved, as edited, and the palettes
//! undo returns to.

use crate::palette::Palette;
use crate::theme::Theme;

#[derive(Clone, Debug)]
pub struct EditedTheme {
    /// `None` until the theme is first saved.
    pub saved: Option<Theme>,
    pub current: Theme,
    history: Vec<Palette>,
}

impl EditedTheme {
    pub fn loaded(theme: Theme) -> Self {
        Self {
            saved: Some(theme.clone()),
            current: theme,
            history: Vec::new(),
        }
    }

    pub fn unsaved(theme: Theme) -> Self {
        Self {
            saved: None,
            current: theme,
            history: Vec::new(),
        }
    }

    pub fn is_modified(&self) -> bool {
        self.saved.as_ref() != Some(&self.current)
    }

    pub fn mark_saved(&mut self) {
        self.saved = Some(self.current.clone());
    }

    /// Changes the palette as one undoable step.
    pub fn change_palette(&mut self, change: impl FnOnce(&mut Palette)) {
        let before = self.current.palette;
        change(&mut self.current.palette);
        self.record_change_from(before);
    }

    /// Records the palette changed directly since `before` as one undoable
    /// step, if it did change.
    pub fn record_change_from(&mut self, before: Palette) {
        if self.current.palette != before {
            self.history.push(before);
        }
    }

    /// Returns to the palette before the last step; false if there is none.
    pub fn undo(&mut self) -> bool {
        match self.history.pop() {
            Some(palette) => {
                self.current.palette = palette;
                true
            }
            None => false,
        }
    }
}
