//! The editor's state and what each key does. It never draws: `ui` does.

use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

use crate::colour::{Colour, Oklch};
use crate::config::Config;
use crate::editor::{Field, Form};
use crate::palette::{ColourName, Palette};
use crate::preview::PreviewKind;
use crate::store::Store;
use crate::targets::{self, Commands, TargetReport};
use crate::theme::{Appearance, TerminalColours, Theme, slug};

/// The OKLCH component the arrow keys change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Channel {
    Lightness,
    Chroma,
    Hue,
}

impl Channel {
    pub const ALL: [Self; 3] = [Self::Lightness, Self::Chroma, Self::Hue];

    /// A small step and, with Shift, a large one.
    fn steps(self) -> (f64, f64) {
        match self {
            Self::Lightness => (0.01, 0.05),
            Self::Chroma => (0.005, 0.02),
            Self::Hue => (2.0, 10.0),
        }
    }

    fn adjust(self, oklch: Oklch, amount: f64) -> Oklch {
        match self {
            Self::Lightness => Oklch {
                lightness: (oklch.lightness + amount).clamp(0.0, 1.0),
                ..oklch
            },
            Self::Chroma => Oklch {
                chroma: (oklch.chroma + amount).max(0.0),
                ..oklch
            },
            Self::Hue => Oklch {
                hue: (oklch.hue + amount).rem_euclid(360.0),
                ..oklch
            },
        }
    }

    /// The editor field that shows this channel.
    pub fn field(self) -> Field {
        match self {
            Self::Lightness => Field::Lightness,
            Self::Chroma => Field::Chroma,
            Self::Hue => Field::Hue,
        }
    }

    fn next(self) -> Self {
        let index = Self::ALL
            .iter()
            .position(|channel| *channel == self)
            .unwrap_or(0);
        Self::ALL[(index + 1) % Self::ALL.len()]
    }

    fn previous(self) -> Self {
        let index = Self::ALL
            .iter()
            .position(|channel| *channel == self)
            .unwrap_or(0);
        Self::ALL[(index + Self::ALL.len() - 1) % Self::ALL.len()]
    }
}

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

/// A theme as last saved, as edited, and the palettes `u` returns to.
#[derive(Clone, Debug)]
pub struct EditedTheme {
    /// `None` until the theme is first saved.
    pub saved: Option<Theme>,
    pub current: Theme,
    history: Vec<Palette>,
}

impl EditedTheme {
    fn loaded(theme: Theme) -> Self {
        Self {
            saved: Some(theme.clone()),
            current: theme,
            history: Vec::new(),
        }
    }

    fn unsaved(theme: Theme) -> Self {
        Self {
            saved: None,
            current: theme,
            history: Vec::new(),
        }
    }

    pub fn is_modified(&self) -> bool {
        self.saved.as_ref() != Some(&self.current)
    }
}

/// The colour last nudged or typed, kept at full precision so steps too
/// small to change an 8-bit channel still add up.
#[derive(Clone, Copy, Debug)]
struct Adjustment {
    theme: usize,
    name: ColourName,
    /// The channel being nudged; `None` after typing, so the next nudge
    /// undoes on its own.
    channel: Option<Channel>,
    oklch: Oklch,
    result: Colour,
}

pub struct Application {
    config: Config,
    store: Store,
    commands: Arc<dyn Commands>,
    themes: Vec<EditedTheme>,
    selected_theme: usize,
    selected_colour: usize,
    channel: Channel,
    mode: Mode,
    preview: PreviewKind,
    status: Option<Status>,
    adjustment: Option<Adjustment>,
    sync: Option<(String, Receiver<Vec<TargetReport>>)>,
    should_quit: bool,
}

impl Application {
    /// Opens the store's themes; an empty store starts with an unsaved copy
    /// of Catppuccin Mocha.
    pub fn new(config: Config, themes: Vec<Theme>, commands: Arc<dyn Commands>) -> Self {
        let store = Store::new(&config.paths.store);
        let mut edited: Vec<EditedTheme> = themes.into_iter().map(EditedTheme::loaded).collect();
        let mut status = None;
        if edited.is_empty() {
            edited.push(EditedTheme::unsaved(Theme {
                name: "Catppuccin Mocha".to_owned(),
                appearance: Appearance::Dark,
                palette: Palette::CATPPUCCIN_MOCHA,
                terminal: TerminalColours::default(),
            }));
            status = Some(Status {
                kind: StatusKind::Information,
                text: format!(
                    "{} holds no theme yet: this copy of Catppuccin Mocha is saved there with w",
                    store.directory().display()
                ),
            });
        }
        Self {
            config,
            store,
            commands,
            themes: edited,
            selected_theme: 0,
            selected_colour: 0,
            channel: Channel::Lightness,
            mode: Mode::Normal,
            preview: PreviewKind::Code,
            status,
            adjustment: None,
            sync: None,
            should_quit: false,
        }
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

    pub fn theme(&self) -> &Theme {
        &self.edited().current
    }

    pub fn selected_colour(&self) -> ColourName {
        ColourName::ALL[self.selected_colour]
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

    /// The selected colour's OKLCH, at the precision being edited.
    pub fn selected_oklch(&self) -> Oklch {
        let colour = self.theme().palette[self.selected_colour()];
        match self.adjustment {
            Some(adjustment)
                if adjustment.theme == self.selected_theme
                    && adjustment.name == self.selected_colour()
                    && adjustment.result == colour =>
            {
                adjustment.oklch
            }
            _ => colour.to_oklch(),
        }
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
        match self.mode.clone() {
            Mode::Normal => self.handle_normal_key(key),
            Mode::Edit(form) => self.handle_edit_key(key, form),
            Mode::NewTheme(buffer) => self.handle_new_theme_key(key, buffer),
            Mode::ConfirmQuit => {
                if matches!(key.code, KeyCode::Char('q')) {
                    self.should_quit = true;
                } else {
                    self.mode = Mode::Normal;
                    self.status = None;
                }
            }
        }
    }

    fn handle_normal_key(&mut self, key: KeyEvent) {
        let shifted = key.modifiers.contains(KeyModifiers::SHIFT);
        match key.code {
            KeyCode::Char('q') | KeyCode::Esc => self.quit(),
            KeyCode::Char('j') | KeyCode::Down => self.move_selection(1),
            KeyCode::Char('k') | KeyCode::Up => self.move_selection(-1),
            KeyCode::Char('g') | KeyCode::Home => self.selected_colour = 0,
            KeyCode::Char('G') | KeyCode::End => self.selected_colour = ColourName::ALL.len() - 1,
            KeyCode::Char('h') | KeyCode::Left => self.adjust(-1.0, shifted),
            KeyCode::Char('l') | KeyCode::Right => self.adjust(1.0, shifted),
            KeyCode::Char('H') => self.adjust(-1.0, true),
            KeyCode::Char('L') => self.adjust(1.0, true),
            KeyCode::Tab => self.channel = self.channel.next(),
            KeyCode::BackTab => self.channel = self.channel.previous(),
            KeyCode::Enter | KeyCode::Char('#') => self.open_editor(Field::Hex),
            KeyCode::Char('e') => self.open_editor(self.channel.field()),
            KeyCode::Char(']') => self.switch_theme(1),
            KeyCode::Char('[') => self.switch_theme(-1),
            KeyCode::Char('1') => self.preview = PreviewKind::Code,
            KeyCode::Char('2') => self.preview = PreviewKind::Markdown,
            KeyCode::Char('3') => self.preview = PreviewKind::Listing,
            KeyCode::Char('D') => self.derive(),
            KeyCode::Char('u') => self.undo(),
            KeyCode::Char('w') => {
                self.save();
            }
            KeyCode::Char('s') => self.save_and_sync(),
            KeyCode::Char('n') => self.mode = Mode::NewTheme(format!("{} copy", self.theme().name)),
            _ => {}
        }
    }

    fn open_editor(&mut self, focused: Field) {
        let colour = self.theme().palette[self.selected_colour()];
        let form = Form::new(focused, colour, self.selected_oklch(), self.theme().palette);
        self.mode = Mode::Edit(Box::new(form));
    }

    /// Typing changes the colour live, one field at a time: Tab and Enter
    /// apply the focused field, Esc returns to the palette as it was.
    fn handle_edit_key(&mut self, key: KeyEvent, mut form: Box<Form>) {
        match key.code {
            KeyCode::Esc => {
                self.themes[self.selected_theme].current.palette = *form.original();
                self.adjustment = None;
                self.mode = Mode::Normal;
                return;
            }
            KeyCode::Enter => {
                if self.apply_field(&mut form) {
                    let edited = &mut self.themes[self.selected_theme];
                    if edited.current.palette != *form.original() {
                        edited.history.push(*form.original());
                    }
                    self.mode = Mode::Normal;
                    return;
                }
            }
            KeyCode::Tab | KeyCode::Down => {
                if self.apply_field(&mut form) {
                    form.move_focus(1);
                }
            }
            KeyCode::BackTab | KeyCode::Up => {
                if self.apply_field(&mut form) {
                    form.move_focus(-1);
                }
            }
            KeyCode::Backspace => form.erase(),
            KeyCode::Char(character) => form.type_character(character),
            _ => {}
        }
        self.mode = Mode::Edit(form);
    }

    /// Applies the focused field to the selected colour and rewrites the
    /// others from the result. False, with an error, if it does not parse.
    fn apply_field(&mut self, form: &mut Form) -> bool {
        let field = form.focused();
        let name = self.selected_colour();
        let colour = self.theme().palette[name];
        let oklch = self.selected_oklch();
        let text = form.text(field);
        // An untouched field would round the colour to its displayed precision.
        if text == field.format(colour, oklch) {
            return true;
        }
        match field.parse(text, colour, oklch) {
            Ok((result, precise)) => {
                self.themes[self.selected_theme].current.palette[name] = result;
                self.adjustment = Some(Adjustment {
                    theme: self.selected_theme,
                    name,
                    channel: None,
                    oklch: precise,
                    result,
                });
                form.fill(result, precise);
                self.status = None;
                true
            }
            Err(error) => {
                self.set_status(StatusKind::Error, error);
                false
            }
        }
    }

    fn handle_new_theme_key(&mut self, key: KeyEvent, mut buffer: String) {
        match key.code {
            KeyCode::Esc => self.mode = Mode::Normal,
            KeyCode::Enter => self.create_theme(buffer.trim()),
            KeyCode::Backspace => {
                buffer.pop();
                self.mode = Mode::NewTheme(buffer);
            }
            KeyCode::Char(character) => {
                buffer.push(character);
                self.mode = Mode::NewTheme(buffer);
            }
            _ => {}
        }
    }

    fn quit(&mut self) {
        let modified: Vec<&str> = self
            .themes
            .iter()
            .filter(|edited| edited.is_modified())
            .map(|edited| edited.current.name.as_str())
            .collect();
        if modified.is_empty() {
            self.should_quit = true;
        } else {
            let text = format!(
                "Unsaved changes in {}: q quits anyway, any other key stays",
                modified.join(", ")
            );
            self.set_status(StatusKind::Error, text);
            self.mode = Mode::ConfirmQuit;
        }
    }

    fn move_selection(&mut self, offset: isize) {
        let count = ColourName::ALL.len() as isize;
        self.selected_colour = (self.selected_colour as isize + offset).rem_euclid(count) as usize;
    }

    fn switch_theme(&mut self, offset: isize) {
        let count = self.themes.len() as isize;
        self.selected_theme = (self.selected_theme as isize + offset).rem_euclid(count) as usize;
        self.adjustment = None;
    }

    /// Records the palette for undo, then changes it.
    fn change_palette(&mut self, change: impl FnOnce(&mut Palette)) {
        let edited = &mut self.themes[self.selected_theme];
        let before = edited.current.palette;
        change(&mut edited.current.palette);
        if edited.current.palette != before {
            edited.history.push(before);
        }
    }

    fn adjust(&mut self, direction: f64, large: bool) {
        let (small_step, large_step) = self.channel.steps();
        let amount = direction * if large { large_step } else { small_step };
        let name = self.selected_colour();
        let start = self.selected_oklch();
        let oklch = match self.channel {
            // Chroma stops at the gamut's edge and steps down from the chroma
            // the colour shows, so no press goes unseen.
            Channel::Chroma => {
                let requested = self.channel.adjust(start.fitted(), amount);
                let fitted = requested.fitted();
                if fitted.chroma < requested.chroma {
                    self.set_status(StatusKind::Information, "Chroma is at the gamut's edge");
                }
                fitted
            }
            // Lightness and hue keep the chroma asked for, so stepping back
            // restores a colour the gamut squeezed on the way.
            Channel::Lightness | Channel::Hue => self.channel.adjust(start, amount),
        };
        let result = Colour::from_oklch(oklch);
        // Consecutive steps on one colour and channel undo together.
        let continuing = self.adjustment.is_some_and(|adjustment| {
            adjustment.theme == self.selected_theme
                && adjustment.name == name
                && adjustment.channel == Some(self.channel)
                && adjustment.result == self.theme().palette[name]
        });
        if continuing {
            self.themes[self.selected_theme].current.palette[name] = result;
        } else {
            self.change_palette(|palette| palette[name] = result);
        }
        self.adjustment = Some(Adjustment {
            theme: self.selected_theme,
            name,
            channel: Some(self.channel),
            oklch,
            result,
        });
    }

    fn derive(&mut self) {
        self.change_palette(|palette| *palette = palette.derive());
        self.adjustment = None;
        self.set_status(
            StatusKind::Information,
            "Derived the 13 in-between colours from the others (u undoes)",
        );
    }

    fn undo(&mut self) {
        let edited = &mut self.themes[self.selected_theme];
        match edited.history.pop() {
            Some(palette) => {
                edited.current.palette = palette;
                self.adjustment = None;
                self.status = None;
            }
            None => self.set_status(StatusKind::Information, "Nothing to undo"),
        }
    }

    fn save(&mut self) -> bool {
        let theme = self.theme().clone();
        match self.store.save(&theme) {
            Ok(path) => {
                self.themes[self.selected_theme].saved = Some(theme);
                self.set_status(StatusKind::Success, format!("Saved {}", path.display()));
                true
            }
            Err(error) => {
                self.set_status(StatusKind::Error, format!("{error:#}"));
                false
            }
        }
    }

    fn save_and_sync(&mut self) {
        if self.sync.is_some() {
            self.set_status(StatusKind::Information, "A sync is already running");
            return;
        }
        if !self.save() {
            return;
        }
        let theme = self.theme().clone();
        let paths = self.config.paths.clone();
        let targets = self.config.targets.clone();
        let commands = Arc::clone(&self.commands);
        let (sender, receiver) = channel();
        std::thread::spawn(move || {
            // The receiver is gone only when the application has quit.
            let _ = sender.send(targets::sync(&theme, &paths, &targets, commands.as_ref()));
        });
        self.set_status(
            StatusKind::Information,
            format!("Syncing {}…", self.theme().name),
        );
        self.sync = Some((self.theme().name.clone(), receiver));
    }

    fn create_theme(&mut self, name: &str) {
        if slug(name).is_empty() {
            self.set_status(StatusKind::Error, "A theme name needs a letter or a digit");
            return;
        }
        if self
            .themes
            .iter()
            .any(|edited| edited.current.slug() == slug(name))
        {
            self.set_status(
                StatusKind::Error,
                format!("A theme is already named {}", slug(name)),
            );
            return;
        }
        let mut theme = self.theme().clone();
        theme.name = name.to_owned();
        self.themes.push(EditedTheme::unsaved(theme));
        self.selected_theme = self.themes.len() - 1;
        self.mode = Mode::Normal;
        self.adjustment = None;
        self.set_status(
            StatusKind::Information,
            format!("Created {name}: w saves it, s saves and syncs it"),
        );
    }

    /// Picks up a finished sync. Called on every tick of the event loop.
    pub fn tick(&mut self) {
        let Some((name, receiver)) = &self.sync else {
            return;
        };
        match receiver.try_recv() {
            Ok(reports) => {
                let failed = reports.iter().any(|report| report.outcome.is_err());
                let summary = reports
                    .iter()
                    .map(|report| match &report.outcome {
                        Ok(text) => format!("{}: {text}", report.target.label()),
                        Err(error) => format!("{} failed: {error}", report.target.label()),
                    })
                    .collect::<Vec<_>>()
                    .join(" · ");
                let kind = if failed {
                    StatusKind::Error
                } else {
                    StatusKind::Success
                };
                let text = format!("Synced {name}. {summary}");
                self.sync = None;
                self.set_status(kind, text);
            }
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => {
                self.sync = None;
                self.set_status(StatusKind::Error, "The sync stopped without a report");
            }
        }
    }

    /// Waits for a running sync to finish, for tests and for quitting cleanly.
    pub fn wait_for_sync(&mut self, deadline: std::time::Duration) {
        let start = std::time::Instant::now();
        while self.sync.is_some() && start.elapsed() < deadline {
            self.tick();
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::targets::tests::RecordedCommands;
    use crate::theme::tests::antarctic_night;

    fn press(application: &mut Application, keys: &str) {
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

    struct Fixture {
        home: tempfile::TempDir,
        application: Application,
        commands: Arc<RecordedCommands>,
    }

    fn fixture(themes: Vec<Theme>) -> Fixture {
        let home = tempfile::tempdir().unwrap();
        let config = Config::defaults(home.path());
        let commands = Arc::new(RecordedCommands::default());
        let application = Application::new(config, themes, commands.clone());
        Fixture {
            home,
            application,
            commands,
        }
    }

    #[test]
    fn an_empty_store_starts_from_catppuccin_mocha() {
        let Fixture { application, .. } = fixture(Vec::new());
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
    fn arrows_nudge_the_focused_channel_and_undo_restores_it() {
        let Fixture {
            mut application, ..
        } = fixture(vec![antarctic_night()]);
        press(&mut application, "j");
        assert_eq!(application.selected_colour(), ColourName::Flamingo);
        let before = application.theme().palette[ColourName::Flamingo];
        let lightness = before.to_oklch().lightness;

        press(&mut application, "hhh");
        let after = application.theme().palette[ColourName::Flamingo];
        assert!((application.selected_oklch().lightness - (lightness - 0.03)).abs() < 1e-9);
        assert!(after.to_oklch().lightness < lightness);
        assert!(application.edited().is_modified());

        press(&mut application, "\tl");
        assert_eq!(application.channel(), Channel::Chroma);
        press(&mut application, "u");
        assert_eq!(
            application.theme().palette[ColourName::Flamingo],
            after,
            "the chroma step undoes alone"
        );
        press(&mut application, "u");
        assert_eq!(
            application.theme().palette[ColourName::Flamingo],
            before,
            "the three steps undo together"
        );
        assert!(!application.edited().is_modified());
    }

    fn editing(application: &Application) -> &Form {
        match application.mode() {
            Mode::Edit(form) => form,
            other => panic!("not editing: {other:?}"),
        }
    }

    #[test]
    fn a_typed_hex_value_replaces_the_colour() {
        let Fixture {
            mut application, ..
        } = fixture(vec![antarctic_night()]);
        press(&mut application, "\n");
        assert_eq!(editing(&application).focused(), Field::Hex);
        assert_eq!(editing(&application).text(Field::Hex), "#f0e4d8");
        press(&mut application, "ABCDEz1\n");
        assert_eq!(application.mode(), &Mode::Normal);
        assert_eq!(
            application.theme().palette[ColourName::Rosewater].to_hex(),
            "#abcde1"
        );

        press(&mut application, "\n\u{8}\u{8}\n");
        assert_eq!(
            editing(&application).text(Field::Hex),
            "#abcd",
            "an incomplete value stays in the editor"
        );
        assert_eq!(application.status().unwrap().kind, StatusKind::Error);
        press(&mut application, "\u{1b}");
        assert_eq!(
            application.theme().palette[ColourName::Rosewater].to_hex(),
            "#abcde1"
        );
    }

    #[test]
    fn each_field_applies_live_and_undoes_as_one_edit() {
        let Fixture {
            mut application, ..
        } = fixture(vec![antarctic_night()]);
        let before = application.theme().palette[ColourName::Rosewater];
        press(&mut application, "\n\t0\t");
        assert_eq!(editing(&application).focused(), Field::Green);
        assert_eq!(
            application.theme().palette[ColourName::Rosewater].to_hex(),
            "#00e4d8",
            "tab applies the red field"
        );
        assert_eq!(editing(&application).text(Field::Hex), "#00e4d8");

        press(&mut application, "\t\t0.5\t");
        assert_eq!(editing(&application).focused(), Field::Chroma);
        assert_eq!(application.selected_oklch().lightness, 0.5);
        assert_eq!(editing(&application).text(Field::Lightness), "0.500");
        press(&mut application, "\n");
        assert_eq!(application.mode(), &Mode::Normal);
        assert_eq!(application.selected_oklch().lightness, 0.5);
        let typed = application.theme().palette[ColourName::Rosewater];

        press(&mut application, "Lu");
        assert_eq!(
            application.theme().palette[ColourName::Rosewater],
            typed,
            "a nudge after typing undoes on its own"
        );
        press(&mut application, "u");
        assert_eq!(application.theme().palette[ColourName::Rosewater], before);
        assert!(!application.edited().is_modified());
    }

    #[test]
    fn chroma_stops_at_the_gamut_edge() {
        let Fixture {
            mut application, ..
        } = fixture(vec![antarctic_night()]);
        press(&mut application, "\t");
        assert_eq!(application.channel(), Channel::Chroma);
        for _ in 0..40 {
            press(&mut application, "L");
        }
        let edge = application.theme().palette[ColourName::Rosewater];
        assert!(application.selected_oklch().chroma < 0.4);
        assert_eq!(
            application.status().unwrap().text,
            "Chroma is at the gamut's edge"
        );
        press(&mut application, "h");
        assert_ne!(
            application.theme().palette[ColourName::Rosewater],
            edge,
            "the first step down shows"
        );
    }

    #[test]
    fn escape_returns_to_the_colour_before_editing() {
        let Fixture {
            mut application, ..
        } = fixture(vec![antarctic_night()]);
        let before = application.theme().palette[ColourName::Rosewater];
        press(&mut application, "\t\te");
        assert_eq!(editing(&application).focused(), Field::Hue);
        press(&mut application, "200\t");
        assert_ne!(application.theme().palette[ColourName::Rosewater], before);
        press(&mut application, "\u{1b}");
        assert_eq!(application.theme().palette[ColourName::Rosewater], before);
        assert!(!application.edited().is_modified());
    }

    #[test]
    fn saving_writes_the_store_and_sync_reports_every_target() {
        let Fixture {
            home,
            mut application,
            commands,
        } = fixture(vec![antarctic_night()]);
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

        let saved = Store::new(home.path().join("nix-config/themes"))
            .load()
            .unwrap();
        assert_eq!(saved, [application.theme().clone()]);
        assert_eq!(
            commands.calls.lock().unwrap().len(),
            2,
            "rex import and bat cache"
        );
    }

    #[test]
    fn quitting_with_unsaved_changes_asks_first() {
        let Fixture {
            mut application, ..
        } = fixture(vec![antarctic_night()]);
        press(&mut application, "lq");
        assert!(!application.should_quit());
        assert_eq!(application.mode(), &Mode::ConfirmQuit);
        press(&mut application, "j");
        assert_eq!(application.mode(), &Mode::Normal);
        press(&mut application, "qq");
        assert!(application.should_quit());
    }

    #[test]
    fn a_new_theme_copies_the_current_one_under_a_free_name() {
        let Fixture {
            mut application, ..
        } = fixture(vec![antarctic_night()]);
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
        let Fixture {
            mut application, ..
        } = fixture(vec![theme]);
        press(&mut application, "D");
        assert_eq!(application.theme().palette, antarctic_night().palette);
        press(&mut application, "u");
        assert_eq!(
            application.theme().palette[ColourName::Mauve],
            Colour::new(0, 0, 0)
        );
    }
}
