//! The terminal's colours: which palette colour, or which fixed value, fills
//! each of its slots.

use std::fmt;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::colour::Colour;
use crate::palette::{ColourName, Palette};

/// One value for each of the terminal's colour slots: a [`ColourReference`]
/// as the theme stores it, or a [`Colour`] once resolved.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TerminalColours<Slot = ColourReference> {
    pub background: Slot,
    pub foreground: Slot,
    pub cursor: Slot,
    pub cursor_text: Slot,
    pub selection_background: Slot,
    pub selection_foreground: Slot,
    /// Black, red, green, yellow, blue, magenta, cyan and white, then their
    /// bright versions.
    pub ansi: [Slot; 16],
}

/// The terminal's colours with every reference resolved.
pub type ResolvedTerminal = TerminalColours<Colour>;

/// A slot other than the 16 ANSI colours.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TerminalRole {
    Background,
    Foreground,
    Cursor,
    CursorText,
    SelectionBackground,
    SelectionForeground,
}

impl TerminalRole {
    pub const ALL: [Self; 6] = [
        Self::Background,
        Self::Foreground,
        Self::Cursor,
        Self::CursorText,
        Self::SelectionBackground,
        Self::SelectionForeground,
    ];
}

/// A slot where the terminal uses a colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TerminalUse {
    Role(TerminalRole),
    /// An ANSI colour, by its number from 0 to 15.
    Ansi(usize),
}

impl<Slot> TerminalColours<Slot> {
    pub fn role(&self, role: TerminalRole) -> &Slot {
        match role {
            TerminalRole::Background => &self.background,
            TerminalRole::Foreground => &self.foreground,
            TerminalRole::Cursor => &self.cursor,
            TerminalRole::CursorText => &self.cursor_text,
            TerminalRole::SelectionBackground => &self.selection_background,
            TerminalRole::SelectionForeground => &self.selection_foreground,
        }
    }

    /// Every slot, the roles first, then the ANSI colours in order.
    pub fn slots(&self) -> impl Iterator<Item = (TerminalUse, &Slot)> {
        let roles = TerminalRole::ALL
            .into_iter()
            .map(|role| (TerminalUse::Role(role), self.role(role)));
        let ansi = self
            .ansi
            .iter()
            .enumerate()
            .map(|(number, slot)| (TerminalUse::Ansi(number), slot));
        roles.chain(ansi)
    }

    /// The same slots, each converted.
    pub fn map<Other>(&self, convert: impl Fn(&Slot) -> Other) -> TerminalColours<Other> {
        TerminalColours {
            background: convert(&self.background),
            foreground: convert(&self.foreground),
            cursor: convert(&self.cursor),
            cursor_text: convert(&self.cursor_text),
            selection_background: convert(&self.selection_background),
            selection_foreground: convert(&self.selection_foreground),
            ansi: self.ansi.each_ref().map(convert),
        }
    }
}

/// Catppuccin's own terminal mapping.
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
