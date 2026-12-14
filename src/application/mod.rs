//! The editor's state and what each key does. It never draws: `ui` does.
//!
//! - [`keys`] maps keys to actions and lists the key bar's hints.
//! - `nudging`, `editing` and `themes` hold what the actions do.
//! - [`EditedTheme`] keeps a theme's undo history, and `sync_job` runs a sync
//!   in the background.

mod edited_theme;
mod editing;
pub mod keys;
mod nudging;
mod sync_job;
mod themes;

#[cfg(test)]
pub(crate) mod test_support;

use std::sync::Arc;
use std::time::{Duration, Instant};

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

pub use edited_theme::EditedTheme;

use crate::colour::Channel;
use crate::config::Config;
use crate::editor::{Field, Form};
use crate::palette::{ColourName, Palette};
use crate::preview::PreviewKind;
use crate::store::Store;
use crate::targets::System;
use crate::theme::{Appearance, TerminalColours, Theme};
use keys::Action;
use nudging::Adjustment;
use sync_job::SyncJob;

/// What the keyboard is doing.
#[derive(Clone, Debug, PartialEq)]
pub enum Mode {
    Normal,
    /// Typing into the selected colour's fields.
    Edit(Box<Form>),
    /// Typing the name of a new theme, copied from the current one.
    NewTheme(String),
    /// Quitting with unsaved changes: `q` again quits, anything else stays.
    ConfirmQuit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatusKind {
    Information,
    Success,
    Error,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Status {
    pub kind: StatusKind,
    pub text: String,
}

pub struct Application {
    config: Config,
    store: Store,
    system: Arc<dyn System>,
    themes: Vec<EditedTheme>,
    selected_theme: usize,
    selected_colour: ColourName,
    channel: Channel,
    mode: Mode,
    preview: PreviewKind,
    status: Option<Status>,
    adjustment: Option<Adjustment>,
    sync: Option<SyncJob>,
    should_quit: bool,
}

impl Application {
    /// Opens `themes`, loaded from `store`; an empty store starts with an
    /// unsaved copy of Catppuccin Mocha.
    pub fn new(config: Config, store: Store, themes: Vec<Theme>, system: Arc<dyn System>) -> Self {
        let mut application = Self {
            config,
            store,
            system,
            themes: themes.into_iter().map(EditedTheme::loaded).collect(),
            selected_theme: 0,
            selected_colour: ColourName::ALL[0],
            channel: Channel::Lightness,
            mode: Mode::Normal,
            preview: PreviewKind::Rust,
            status: None,
            adjustment: None,
            sync: None,
            should_quit: false,
        };
        if application.themes.is_empty() {
            application.open_catppuccin_mocha();
        }
        application
    }

    fn open_catppuccin_mocha(&mut self) {
        self.themes.push(EditedTheme::unsaved(Theme {
            name: "Catppuccin Mocha".to_owned(),
            appearance: Appearance::Dark,
            palette: Palette::CATPPUCCIN_MOCHA,
            terminal: TerminalColours::default(),
        }));
        let text = format!(
            "{} holds no theme yet: this copy of Catppuccin Mocha is saved there with w",
            self.store.directory().display()
        );
        self.set_status(StatusKind::Information, text);
    }

    pub fn themes(&self) -> &[EditedTheme] {
        &self.themes
    }

    pub fn selected_theme_index(&self) -> usize {
        self.selected_theme
    }

    pub fn edited(&self) -> &EditedTheme {
        &self.themes[self.selected_theme]
    }

    fn edited_mut(&mut self) -> &mut EditedTheme {
        &mut self.themes[self.selected_theme]
    }

    pub fn theme(&self) -> &Theme {
        &self.edited().current
    }

    pub fn selected_colour(&self) -> ColourName {
        self.selected_colour
    }

    pub fn channel(&self) -> Channel {
        self.channel
    }

    pub fn mode(&self) -> &Mode {
        &self.mode
    }

    pub fn preview(&self) -> PreviewKind {
        self.preview
    }

    pub fn status(&self) -> Option<&Status> {
        self.status.as_ref()
    }

    pub fn is_syncing(&self) -> bool {
        self.sync.is_some()
    }

    pub fn should_quit(&self) -> bool {
        self.should_quit
    }

    fn set_status(&mut self, kind: StatusKind, text: impl Into<String>) {
        self.status = Some(Status {
            kind,
            text: text.into(),
        });
    }

    pub fn handle_key(&mut self, key: KeyEvent) {
        if key.kind == KeyEventKind::Release {
            return;
        }
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
            self.should_quit = true;
            return;
        }
        // Each handler puts back the mode it leaves the keyboard in.
        match std::mem::replace(&mut self.mode, Mode::Normal) {
            Mode::Normal => {
                if let Some(action) = keys::action(key) {
                    self.perform(action);
                }
            }
            Mode::Edit(form) => self.handle_edit_key(key, form),
            Mode::NewTheme(name) => self.handle_new_theme_key(key, name),
            Mode::ConfirmQuit => self.handle_confirm_quit_key(key),
        }
    }

    fn perform(&mut self, action: Action) {
        match action {
            Action::Quit => self.quit(),
            Action::SelectNextColour => self.selected_colour = self.selected_colour.cycled(1),
            Action::SelectPreviousColour => self.selected_colour = self.selected_colour.cycled(-1),
            Action::SelectFirstColour => self.selected_colour = ColourName::ALL[0],
            Action::SelectLastColour => {
                self.selected_colour = ColourName::ALL[ColourName::ALL.len() - 1];
            }
            Action::Lower { large } => self.nudge(-1.0, large),
            Action::Raise { large } => self.nudge(1.0, large),
            Action::NextChannel => self.channel = self.channel.cycled(1),
            Action::PreviousChannel => self.channel = self.channel.cycled(-1),
            Action::EditHex => self.open_editor(Field::Hex),
            Action::EditChannel => self.open_editor(Field::from(self.channel)),
            Action::NextTheme => self.switch_theme(1),
            Action::PreviousTheme => self.switch_theme(-1),
            Action::ShowPreview(kind) => self.preview = kind,
            Action::Derive => self.derive(),
            Action::Undo => self.undo(),
            Action::Save => {
                self.save();
            }
            Action::SaveAndSync => self.save_and_sync(),
            Action::NewTheme => self.start_new_theme(),
        }
    }

    /// Quits, or with unsaved changes asks first.
    fn quit(&mut self) {
        let modified: Vec<&str> = self
            .themes
            .iter()
            .filter(|edited| edited.is_modified())
            .map(|edited| edited.current.name.as_str())
            .collect();
        if modified.is_empty() {
            self.should_quit = true;
            return;
        }
        let text = format!(
            "Unsaved changes in {}: q quits anyway, any other key stays",
            modified.join(", ")
        );
        self.set_status(StatusKind::Error, text);
        self.mode = Mode::ConfirmQuit;
    }

    fn handle_confirm_quit_key(&mut self, key: KeyEvent) {
        if key.code == KeyCode::Char('q') {
            self.should_quit = true;
        } else {
            self.status = None;
        }
    }

    /// Picks up a finished sync. Called on every tick of the event loop.
    pub fn tick(&mut self) {
        if let Some(status) = self.sync.as_ref().and_then(SyncJob::finished) {
            self.sync = None;
            self.status = Some(status);
        }
    }

    /// Waits for a running sync to finish, for tests and for quitting cleanly.
    pub fn wait_for_sync(&mut self, timeout: Duration) {
        let start = Instant::now();
        while self.sync.is_some() && start.elapsed() < timeout {
            self.tick();
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::test_support::{fixture, press};
    use super::*;
    use crate::theme::tests::antarctic_night;

    #[test]
    fn an_empty_store_starts_from_catppuccin_mocha() {
        let application = fixture(Vec::new()).application;
        assert_eq!(application.theme().palette, Palette::CATPPUCCIN_MOCHA);
        assert!(application.edited().is_modified());
        assert!(
            application
                .status()
                .unwrap()
                .text
                .contains("holds no theme yet")
        );
    }

    #[test]
    fn quitting_with_unsaved_changes_asks_first() {
        let mut application = fixture(vec![antarctic_night()]).application;
        press(&mut application, "lq");
        assert!(!application.should_quit());
        assert_eq!(application.mode(), &Mode::ConfirmQuit);
        press(&mut application, "j");
        assert_eq!(application.mode(), &Mode::Normal);
        press(&mut application, "qq");
        assert!(application.should_quit());
    }
}
