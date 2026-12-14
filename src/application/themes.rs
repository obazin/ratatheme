//! The open themes: switching between them, creating, changing, undoing,
//! saving and syncing them.

use std::sync::Arc;

use ratatui::crossterm::event::{KeyCode, KeyEvent};

use super::sync_job::SyncJob;
use super::{Application, EditedTheme, Mode, StatusKind};
use crate::theme::slug;

impl Application {
    pub(super) fn switch_theme(&mut self, offset: isize) {
        let count = self.themes.len() as isize;
        self.selected_theme = (self.selected_theme as isize + offset).rem_euclid(count) as usize;
        self.adjustment = None;
    }

    pub(super) fn start_new_theme(&mut self) {
        self.mode = Mode::NewTheme(format!("{} copy", self.theme().name));
    }

    pub(super) fn handle_new_theme_key(&mut self, key: KeyEvent, mut name: String) {
        match key.code {
            KeyCode::Esc => return,
            KeyCode::Enter if self.create_theme(name.trim()) => return,
            KeyCode::Backspace => {
                name.pop();
            }
            KeyCode::Char(character) => name.push(character),
            _ => {}
        }
        self.mode = Mode::NewTheme(name);
    }

    /// Opens a copy of the current theme as `name`; false, with an error, if
    /// the name is unusable or taken.
    fn create_theme(&mut self, name: &str) -> bool {
        if slug(name).is_empty() {
            self.set_status(StatusKind::Error, "A theme name needs a letter or a digit");
            return false;
        }
        if self
            .themes
            .iter()
            .any(|edited| edited.current.slug() == slug(name))
        {
            let text = format!("A theme is already named {}", slug(name));
            self.set_status(StatusKind::Error, text);
            return false;
        }
        let mut theme = self.theme().clone();
        theme.name = name.to_owned();
        self.themes.push(EditedTheme::unsaved(theme));
        self.selected_theme = self.themes.len() - 1;
        self.adjustment = None;
        self.set_status(
            StatusKind::Information,
            format!("Created {name}: w saves it, s saves and syncs it"),
        );
        true
    }

    pub(super) fn derive(&mut self) {
        self.edited_mut()
            .change_palette(|palette| *palette = palette.derive());
        self.adjustment = None;
        self.set_status(
            StatusKind::Information,
            "Derived the 13 in-between colours from the others (u undoes)",
        );
    }

    pub(super) fn undo(&mut self) {
        if self.edited_mut().undo() {
            self.adjustment = None;
            self.status = None;
        } else {
            self.set_status(StatusKind::Information, "Nothing to undo");
        }
    }

    /// Saves the current theme; false, with an error, if it could not.
    pub(super) fn save(&mut self) -> bool {
        match self.store.save(self.theme()) {
            Ok(path) => {
                self.edited_mut().mark_saved();
                self.set_status(StatusKind::Success, format!("Saved {}", path.display()));
                true
            }
            Err(error) => {
                self.set_status(StatusKind::Error, format!("{error:#}"));
                false
            }
        }
    }

    pub(super) fn save_and_sync(&mut self) {
        if self.sync.is_some() {
            self.set_status(StatusKind::Information, "A sync is already running");
            return;
        }
        if !self.save() {
            return;
        }
        let job = SyncJob::start(self.theme().clone(), &self.config, Arc::clone(&self.system));
        self.set_status(
            StatusKind::Information,
            format!("Syncing {}…", job.theme_name()),
        );
        self.sync = Some(job);
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::super::test_support::{fixture, press};
    use super::*;
    use crate::colour::Colour;
    use crate::palette::ColourName;
    use crate::store::Store;
    use crate::theme::tests::antarctic_night;

    #[test]
    fn saving_writes_the_store_and_sync_reports_every_target() {
        let setup = fixture(vec![antarctic_night()]);
        let mut application = setup.application;
        press(&mut application, "Gl");
        press(&mut application, "s");
        assert!(application.is_syncing());
        application.wait_for_sync(Duration::from_secs(5));
        let status = application.status().unwrap().clone();
        assert_eq!(status.kind, StatusKind::Success, "{}", status.text);
        assert!(
            status
                .text
                .starts_with("Synced Antarctic Night. Rex: imported · Ghostty: written"),
            "{}",
            status.text
        );
        assert!(!application.edited().is_modified());

        let saved = Store::new(setup.home.path().join("nix-config/themes"))
            .load()
            .unwrap();
        assert_eq!(saved, [application.theme().clone()]);
        assert_eq!(
            setup.system.calls.lock().unwrap().len(),
            2,
            "rex import and bat cache"
        );
    }

    #[test]
    fn a_new_theme_copies_the_current_one_under_a_free_name() {
        let mut application = fixture(vec![antarctic_night()]).application;
        press(&mut application, "n");
        assert_eq!(
            application.mode(),
            &Mode::NewTheme("Antarctic Night copy".to_owned())
        );
        for _ in 0.."Antarctic Night copy".len() {
            press(&mut application, "\u{8}");
        }
        press(&mut application, "antarctic night\n");
        assert_eq!(
            application.status().unwrap().kind,
            StatusKind::Error,
            "the slug is taken"
        );
        press(&mut application, "\u{8}\u{8}\u{8}\u{8}\u{8}Dawn\n");
        assert_eq!(application.themes().len(), 2);
        assert_eq!(application.theme().name, "antarctic Dawn");
        assert_eq!(application.theme().palette, antarctic_night().palette);
        press(&mut application, "[");
        assert_eq!(application.theme().name, "Antarctic Night");
    }

    #[test]
    fn derive_recomputes_the_in_between_colours_and_undoes() {
        let mut theme = antarctic_night();
        theme.palette[ColourName::Mauve] = Colour::new(0, 0, 0);
        let mut application = fixture(vec![theme]).application;
        press(&mut application, "D");
        assert_eq!(application.theme().palette, antarctic_night().palette);
        press(&mut application, "u");
        assert_eq!(
            application.theme().palette[ColourName::Mauve],
            Colour::new(0, 0, 0)
        );
    }
}
