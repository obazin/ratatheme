//! A theme as the store keeps it: a name, light or dark, the palette, and
//! which colours fill the terminal's slots.

use std::fmt;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::colour::Colour;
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

/// The terminal's colours, each one a palette colour by name or a fixed hex
/// value. The default is Catppuccin's own terminal mapping.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TerminalColours {
    pub background: ColourReference,
    pub foreground: ColourReference,
    pub cursor: ColourReference,
    pub cursor_text: ColourReference,
    pub selection_background: ColourReference,
    pub selection_foreground: ColourReference,
    /// Black, red, green, yellow, blue, magenta, cyan and white, then their
    /// bright versions.
    pub ansi: [ColourReference; 16],
}

impl Default for TerminalColours {
    fn default() -> Self {
        use ColourName::*;
        let named = ColourReference::Named;
        Self {
            background: named(Base),
            foreground: named(Text),
            cursor: named(Rosewater),
            cursor_text: named(Base),
            selection_background: named(Surface2),
            selection_foreground: named(Text),
            ansi: [
                Surface1, Red, Green, Yellow, Blue, Pink, Teal, Subtext1, Surface2, Red, Green,
                Yellow, Blue, Pink, Teal, Subtext0,
            ]
            .map(named),
        }
    }
}

/// A terminal colour: a palette colour, written by name, or `#rrggbb`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColourReference {
    Named(ColourName),
    Literal(Colour),
}

impl ColourReference {
    pub fn resolve(self, palette: &Palette) -> Colour {
        match self {
            Self::Named(name) => palette[name],
            Self::Literal(colour) => colour,
        }
    }
}

impl fmt::Display for ColourReference {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Named(name) => name.fmt(formatter),
            Self::Literal(colour) => colour.fmt(formatter),
        }
    }
}

impl Serialize for ColourReference {
    fn serialize<Output: Serializer>(
        &self,
        serializer: Output,
    ) -> Result<Output::Ok, Output::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for ColourReference {
    fn deserialize<Input: Deserializer<'de>>(deserializer: Input) -> Result<Self, Input::Error> {
        let text = String::deserialize(deserializer)?;
        if text.starts_with('#') {
            return text
                .parse()
                .map(Self::Literal)
                .map_err(serde::de::Error::custom);
        }
        ColourName::from_name(&text)
            .map(Self::Named)
            .ok_or_else(|| {
                serde::de::Error::custom(format!(
                    "`{text}` is neither a palette colour nor #rrggbb"
                ))
            })
    }
}

/// The terminal's colours with every reference resolved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResolvedTerminal {
    pub background: Colour,
    pub foreground: Colour,
    pub cursor: Colour,
    pub cursor_text: Colour,
    pub selection_background: Colour,
    pub selection_foreground: Colour,
    pub ansi: [Colour; 16],
}

impl Theme {
    /// The file and module name: lower case, words joined by hyphens.
    pub fn slug(&self) -> String {
        slug(&self.name)
    }

    pub fn terminal(&self) -> ResolvedTerminal {
        let resolve = |reference: ColourReference| reference.resolve(&self.palette);
        let terminal = &self.terminal;
        ResolvedTerminal {
            background: resolve(terminal.background),
            foreground: resolve(terminal.foreground),
            cursor: resolve(terminal.cursor),
            cursor_text: resolve(terminal.cursor_text),
            selection_background: resolve(terminal.selection_background),
            selection_foreground: resolve(terminal.selection_foreground),
            ansi: terminal.ansi.map(resolve),
        }
    }

    /// Where the terminal uses `name`, as short labels: `background`, `ansi 4`.
    pub fn terminal_uses(&self, name: ColourName) -> Vec<String> {
        let reference = ColourReference::Named(name);
        let terminal = &self.terminal;
        let mut uses: Vec<String> = [
            ("background", terminal.background),
            ("foreground", terminal.foreground),
            ("cursor", terminal.cursor),
            ("cursor text", terminal.cursor_text),
            ("selection", terminal.selection_background),
            ("selected text", terminal.selection_foreground),
        ]
        .into_iter()
        .filter(|(_, used)| *used == reference)
        .map(|(label, _)| label.to_owned())
        .collect();
        uses.extend(
            terminal
                .ansi
                .iter()
                .enumerate()
                .filter(|(_, used)| **used == reference)
                .map(|(slot, _)| format!("ansi {slot}")),
        );
        uses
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
        Theme::from_toml(include_str!("../tests/fixtures/antarctic-night.toml")).unwrap()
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
        assert_eq!(theme.terminal_uses(ColourName::Red), ["ansi 1", "ansi 9"]);
        assert_eq!(
            theme.terminal_uses(ColourName::Base),
            ["background", "cursor text"]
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
