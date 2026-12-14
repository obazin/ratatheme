//! The 26 colours of a theme, named as Catppuccin names them, and the
//! derivation (`derivation`) that fills in the colours a terminal theme has
//! no slot for.

mod colour_name;
mod derivation;

use std::collections::BTreeMap;
use std::ops::{Index, IndexMut};

use serde::de::Error as _;
use serde::ser::SerializeMap;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

pub use colour_name::ColourName;

use crate::colour::Colour;

/// One colour for each [`ColourName`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Palette {
    colours: [Colour; 26],
}

impl Palette {
    /// Catppuccin Mocha, the palette derivation measures every shift against.
    pub const CATPPUCCIN_MOCHA: Self = Self {
        colours: [
            Colour::new(0xf5, 0xe0, 0xdc),
            Colour::new(0xf2, 0xcd, 0xcd),
            Colour::new(0xf5, 0xc2, 0xe7),
            Colour::new(0xcb, 0xa6, 0xf7),
            Colour::new(0xf3, 0x8b, 0xa8),
            Colour::new(0xeb, 0xa0, 0xac),
            Colour::new(0xfa, 0xb3, 0x87),
            Colour::new(0xf9, 0xe2, 0xaf),
            Colour::new(0xa6, 0xe3, 0xa1),
            Colour::new(0x94, 0xe2, 0xd5),
            Colour::new(0x89, 0xdc, 0xeb),
            Colour::new(0x74, 0xc7, 0xec),
            Colour::new(0x89, 0xb4, 0xfa),
            Colour::new(0xb4, 0xbe, 0xfe),
            Colour::new(0xcd, 0xd6, 0xf4),
            Colour::new(0xba, 0xc2, 0xde),
            Colour::new(0xa6, 0xad, 0xc8),
            Colour::new(0x93, 0x99, 0xb2),
            Colour::new(0x7f, 0x84, 0x9c),
            Colour::new(0x6c, 0x70, 0x86),
            Colour::new(0x58, 0x5b, 0x70),
            Colour::new(0x45, 0x47, 0x5a),
            Colour::new(0x31, 0x32, 0x44),
            Colour::new(0x1e, 0x1e, 0x2e),
            Colour::new(0x18, 0x18, 0x25),
            Colour::new(0x11, 0x11, 0x1b),
        ],
    };

    pub fn iter(&self) -> impl Iterator<Item = (ColourName, Colour)> + '_ {
        ColourName::ALL.into_iter().map(|name| (name, self[name]))
    }

    /// The palette with every derived colour recomputed from the others,
    /// each shifted from Catppuccin Mocha the way its neighbours were.
    pub fn derive(&self) -> Self {
        derivation::derive(self)
    }
}

impl Index<ColourName> for Palette {
    type Output = Colour;

    fn index(&self, name: ColourName) -> &Colour {
        &self.colours[name.index()]
    }
}

impl IndexMut<ColourName> for Palette {
    fn index_mut(&mut self, name: ColourName) -> &mut Colour {
        &mut self.colours[name.index()]
    }
}

/// A table of the 26 names in Catppuccin's order.
impl Serialize for Palette {
    fn serialize<Output: Serializer>(
        &self,
        serializer: Output,
    ) -> Result<Output::Ok, Output::Error> {
        let mut map = serializer.serialize_map(Some(self.colours.len()))?;
        for (name, colour) in self.iter() {
            map.serialize_entry(name.as_str(), &colour)?;
        }
        map.end()
    }
}

impl<'de> Deserialize<'de> for Palette {
    fn deserialize<Input: Deserializer<'de>>(deserializer: Input) -> Result<Self, Input::Error> {
        let mut table = BTreeMap::<ColourName, Colour>::deserialize(deserializer)?;
        let missing: Vec<&str> = ColourName::ALL
            .into_iter()
            .filter(|name| !table.contains_key(name))
            .map(ColourName::as_str)
            .collect();
        if !missing.is_empty() {
            return Err(Input::Error::custom(format!(
                "the palette lacks {}",
                missing.join(", ")
            )));
        }
        let mut palette = Self::CATPPUCCIN_MOCHA;
        for name in ColourName::ALL {
            palette[name] = table.remove(&name).expect("checked above");
        }
        Ok(palette)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Antarctic Night's anchors from Rex's settings, with the derived colours
    /// computed for its Neovim port before ratatheme existed.
    const ANTARCTIC_NIGHT: [(ColourName, &str); 26] = [
        (ColourName::Rosewater, "#f0e4d8"),
        (ColourName::Flamingo, "#efcdcc"),
        (ColourName::Pink, "#f0c6e2"),
        (ColourName::Mauve, "#cba8f3"),
        (ColourName::Red, "#ee8ea8"),
        (ColourName::Maroon, "#e7a1ab"),
        (ColourName::Peach, "#f4ba87"),
        (ColourName::Yellow, "#f4e7ab"),
        (ColourName::Green, "#a3e8a1"),
        (ColourName::Teal, "#91e7d1"),
        (ColourName::Sky, "#85e6ee"),
        (ColourName::Sapphire, "#70d0ef"),
        (ColourName::Blue, "#86b8fa"),
        (ColourName::Lavender, "#b2bffd"),
        (ColourName::Text, "#b4c9eb"),
        (ColourName::Subtext1, "#b6c6da"),
        (ColourName::Subtext0, "#a3b0c8"),
        (ColourName::Overlay2, "#909bb2"),
        (ColourName::Overlay1, "#7c869c"),
        (ColourName::Overlay0, "#697286"),
        (ColourName::Surface2, "#565d70"),
        (ColourName::Surface1, "#44485a"),
        (ColourName::Surface0, "#303444"),
        (ColourName::Base, "#1d1f2e"),
        (ColourName::Mantle, "#171925"),
        (ColourName::Crust, "#11121a"),
    ];

    fn antarctic_night() -> Palette {
        let mut palette = Palette::CATPPUCCIN_MOCHA;
        for (name, hex) in ANTARCTIC_NIGHT {
            palette[name] = Colour::from_hex(hex).unwrap();
        }
        palette
    }

    #[test]
    fn derive_reproduces_antarctic_nights_neovim_port() {
        let expected = antarctic_night();
        let mut anchors_only = expected;
        for name in ColourName::ALL.into_iter().filter(|name| name.is_derived()) {
            anchors_only[name] = Colour::new(0, 0, 0);
        }
        let derived = anchors_only.derive();
        for name in ColourName::ALL {
            assert_eq!(derived[name], expected[name], "{name}");
        }
    }

    #[test]
    fn derive_keeps_anchors_and_stays_close_to_catppuccin_mocha() {
        let mocha = Palette::CATPPUCCIN_MOCHA;
        let derived = mocha.derive();
        for name in ColourName::ALL {
            let (from, to) = (mocha[name], derived[name]);
            if !name.is_derived() {
                assert_eq!(to, from, "{name}");
            }
            // Mocha's overlays and surface0 are not exact blends, so they land
            // a step or two away.
            let distance = [
                from.red.abs_diff(to.red),
                from.green.abs_diff(to.green),
                from.blue.abs_diff(to.blue),
            ];
            assert!(
                distance.iter().all(|channel| *channel <= 2),
                "{name}: {from} became {to}"
            );
        }
    }

    #[test]
    fn thirteen_colours_are_derived() {
        let derived: Vec<&str> = ColourName::ALL
            .into_iter()
            .filter(|name| name.is_derived())
            .map(ColourName::as_str)
            .collect();
        assert_eq!(
            derived,
            [
                "flamingo", "mauve", "maroon", "peach", "sky", "sapphire", "lavender", "overlay2",
                "overlay1", "overlay0", "surface0", "mantle", "crust"
            ]
        );
    }
    #[test]
    fn names_round_trip() {
        for name in ColourName::ALL {
            assert_eq!(ColourName::from_name(name.as_str()), Some(name));
        }
        assert_eq!(ColourName::from_name("magenta"), None);
    }
}
