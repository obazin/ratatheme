//! The names of a theme's 26 colours, as Catppuccin names them.

use std::fmt;

use serde::{Deserialize, Serialize};

use super::derivation;

/// A colour's role, in Catppuccin's order: accents, then text, overlays,
/// surfaces and backgrounds from light to dark.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ColourName {
    Rosewater,
    Flamingo,
    Pink,
    Mauve,
    Red,
    Maroon,
    Peach,
    Yellow,
    Green,
    Teal,
    Sky,
    Sapphire,
    Blue,
    Lavender,
    Text,
    Subtext1,
    Subtext0,
    Overlay2,
    Overlay1,
    Overlay0,
    Surface2,
    Surface1,
    Surface0,
    Base,
    Mantle,
    Crust,
}

impl ColourName {
    pub const ALL: [Self; 26] = [
        Self::Rosewater,
        Self::Flamingo,
        Self::Pink,
        Self::Mauve,
        Self::Red,
        Self::Maroon,
        Self::Peach,
        Self::Yellow,
        Self::Green,
        Self::Teal,
        Self::Sky,
        Self::Sapphire,
        Self::Blue,
        Self::Lavender,
        Self::Text,
        Self::Subtext1,
        Self::Subtext0,
        Self::Overlay2,
        Self::Overlay1,
        Self::Overlay0,
        Self::Surface2,
        Self::Surface1,
        Self::Surface0,
        Self::Base,
        Self::Mantle,
        Self::Crust,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Rosewater => "rosewater",
            Self::Flamingo => "flamingo",
            Self::Pink => "pink",
            Self::Mauve => "mauve",
            Self::Red => "red",
            Self::Maroon => "maroon",
            Self::Peach => "peach",
            Self::Yellow => "yellow",
            Self::Green => "green",
            Self::Teal => "teal",
            Self::Sky => "sky",
            Self::Sapphire => "sapphire",
            Self::Blue => "blue",
            Self::Lavender => "lavender",
            Self::Text => "text",
            Self::Subtext1 => "subtext1",
            Self::Subtext0 => "subtext0",
            Self::Overlay2 => "overlay2",
            Self::Overlay1 => "overlay1",
            Self::Overlay0 => "overlay0",
            Self::Surface2 => "surface2",
            Self::Surface1 => "surface1",
            Self::Surface0 => "surface0",
            Self::Base => "base",
            Self::Mantle => "mantle",
            Self::Crust => "crust",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|colour_name| colour_name.as_str() == name)
    }

    /// Whether [`Palette::derive`](super::Palette::derive) recomputes this
    /// colour; every other colour is an anchor it reads.
    pub fn is_derived(self) -> bool {
        derivation::is_derived(self)
    }

    /// The colour's position in [`ColourName::ALL`].
    pub fn index(self) -> usize {
        self as usize
    }

    /// The colour `offset` places along [`ColourName::ALL`], wrapping around.
    pub fn cycled(self, offset: isize) -> Self {
        let count = Self::ALL.len() as isize;
        Self::ALL[(self.index() as isize + offset).rem_euclid(count) as usize]
    }
}

impl fmt::Display for ColourName {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}
