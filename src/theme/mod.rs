//! A theme as the store keeps it: a name, light or dark, the palette, and
//! which colours fill the terminal's slots (`terminal`).

mod terminal;

use serde::{Deserialize, Serialize};

pub use terminal::{ColourReference, ResolvedTerminal, TerminalColours, TerminalRole, TerminalUse};

use crate::palette::{ColourName, Palette};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Theme {
    pub name: String,
    pub appearance: Appearance,
    pub palette: Palette,
    #[serde(default)]
    pub terminal: TerminalColours,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Appearance {
    Dark,
    Light,
}

impl Appearance {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Dark => "dark",
            Self::Light => "light",
        }
    }
}

impl Theme {
    /// The file and module name: lower case, words joined by hyphens.
    pub fn slug(&self) -> String {
        slug(&self.name)
    }

    pub fn terminal(&self) -> ResolvedTerminal {
        self.terminal
            .map(|reference| reference.resolve(&self.palette))
    }

    /// Every slot where the terminal uses the palette colour `name`.
    pub fn terminal_uses(&self, name: ColourName) -> Vec<TerminalUse> {
        let reference = ColourReference::Named(name);
        self.terminal
            .slots()
            .filter(|(_, slot)| **slot == reference)
            .map(|(terminal_use, _)| terminal_use)
            .collect()
    }

    pub fn to_toml(&self) -> String {
        toml::to_string(self).expect("a theme always serialises")
    }

    pub fn from_toml(text: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(text)
    }
}

pub fn slug(name: &str) -> String {
    name.split(|character: char| !character.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_ascii_lowercase)
        .collect::<Vec<_>>()
        .join("-")
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Antarctic Night as Rex's settings hold it.
    pub(crate) fn antarctic_night() -> Theme {
        Theme::from_toml(include_str!("../../tests/fixtures/antarctic-night.toml")).unwrap()
    }

    #[test]
    fn toml_round_trips() {
        let theme = antarctic_night();
        assert_eq!(Theme::from_toml(&theme.to_toml()).unwrap(), theme);
    }

    #[test]
    fn terminal_defaults_to_catppuccins_mapping() {
        let mut text = antarctic_night().to_toml();
        let start = text.find("[terminal]").unwrap();
        text.truncate(start);
        let theme = Theme::from_toml(&text).unwrap();
        assert_eq!(theme.terminal, TerminalColours::default());
        let terminal = theme.terminal();
        assert_eq!(terminal.background.to_hex(), "#1d1f2e");
        assert_eq!(terminal.ansi[0].to_hex(), "#44485a");
        assert_eq!(terminal.ansi[15].to_hex(), "#a3b0c8");
    }

    #[test]
    fn terminal_colours_take_names_or_hex_values() {
        let text = antarctic_night()
            .to_toml()
            .replace("cursor = \"rosewater\"", "cursor = \"#ff0000\"");
        let theme = Theme::from_toml(&text).unwrap();
        assert_eq!(theme.terminal().cursor.to_hex(), "#ff0000");
        let error = Theme::from_toml(&text.replace("\"#ff0000\"", "\"magenta\"")).unwrap_err();
        assert!(
            error.to_string().contains("neither a palette colour"),
            "{error}"
        );
    }

    #[test]
    fn a_missing_palette_colour_is_named() {
        let text = antarctic_night()
            .to_toml()
            .replace("mauve = \"#cba8f3\"\n", "");
        let error = Theme::from_toml(&text).unwrap_err();
        assert!(error.to_string().contains("lacks mauve"), "{error}");
    }

    #[test]
    fn terminal_uses_lists_every_slot() {
        let theme = antarctic_night();
        assert_eq!(
            theme.terminal_uses(ColourName::Red),
            [TerminalUse::Ansi(1), TerminalUse::Ansi(9)]
        );
        assert_eq!(
            theme.terminal_uses(ColourName::Base),
            [
                TerminalUse::Role(TerminalRole::Background),
                TerminalUse::Role(TerminalRole::CursorText)
            ]
        );
        assert!(theme.terminal_uses(ColourName::Mauve).is_empty());
    }

    #[test]
    fn slugs_join_lower_case_words() {
        assert_eq!(slug("Antarctic Night"), "antarctic-night");
        assert_eq!(slug("mocha-night"), "mocha-night");
        assert_eq!(slug("  Rosé  Pine 2 "), "ros-pine-2");
    }
}
