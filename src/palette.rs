//! The 26 colours of a theme, named as Catppuccin names them, and the
//! derivation that fills in the colours a terminal theme has no slot for.

use std::collections::BTreeMap;
use std::fmt;
use std::ops::{Index, IndexMut};

use serde::de::Error as _;
use serde::ser::SerializeMap;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::colour::{Colour, Hls};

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

    /// The colours [`Palette::derive`] recomputes; every other colour is an
    /// anchor it reads.
    pub const DERIVED: [Self; 13] = [
        Self::Flamingo,
        Self::Maroon,
        Self::Peach,
        Self::Mauve,
        Self::Sky,
        Self::Sapphire,
        Self::Lavender,
        Self::Overlay2,
        Self::Overlay1,
        Self::Overlay0,
        Self::Surface0,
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

    pub fn is_derived(self) -> bool {
        Self::DERIVED.contains(&self)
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

    /// Recomputes the [`ColourName::DERIVED`] colours from the anchors, each
    /// shifted from Catppuccin Mocha the way its neighbours were:
    ///
    /// - flamingo, maroon, peach, mauve, sky, sapphire and lavender take the
    ///   hue shift, saturation ratio and lightness change of the two terminal
    ///   accents (red, yellow, green, teal, blue, pink) on either side of them
    ///   in Mocha's hue circle, weighted by how close they sit;
    /// - the overlays are spaced evenly between surface2 and subtext0;
    /// - surface0 sits halfway between base and surface1;
    /// - mantle and crust are darkened from base by Mocha's lightness steps.
    pub fn derive(&self) -> Self {
        let reference = Self::CATPPUCCIN_MOCHA;
        let mut anchors: Vec<Shift> = [
            ColourName::Red,
            ColourName::Yellow,
            ColourName::Green,
            ColourName::Teal,
            ColourName::Blue,
            ColourName::Pink,
        ]
        .into_iter()
        .map(|name| Shift::between(reference[name].to_hls(), self[name].to_hls()))
        .collect();
        anchors.sort_by(|first, second| first.source_hue.total_cmp(&second.source_hue));

        let mut derived = *self;
        for name in [
            ColourName::Flamingo,
            ColourName::Maroon,
            ColourName::Peach,
            ColourName::Mauve,
            ColourName::Sky,
            ColourName::Sapphire,
            ColourName::Lavender,
        ] {
            derived[name] = Shift::interpolated(&anchors, reference[name].to_hls().hue)
                .apply(reference[name].to_hls());
        }
        for (name, fraction) in [
            (ColourName::Overlay0, 0.25),
            (ColourName::Overlay1, 0.5),
            (ColourName::Overlay2, 0.75),
        ] {
            derived[name] = self[ColourName::Surface2].mix(self[ColourName::Subtext0], fraction);
        }
        derived[ColourName::Surface0] = self[ColourName::Base].mix(self[ColourName::Surface1], 0.5);
        let base = self[ColourName::Base].to_hls();
        for name in [ColourName::Mantle, ColourName::Crust] {
            let step =
                reference[ColourName::Base].to_hls().lightness - reference[name].to_hls().lightness;
            derived[name] = Colour::from_hls(Hls {
                lightness: base.lightness - step,
                ..base
            });
        }
        derived
    }
}

/// How one colour moved away from its Catppuccin Mocha counterpart.
#[derive(Clone, Copy, Debug)]
struct Shift {
    source_hue: f64,
    hue: f64,
    saturation_ratio: f64,
    lightness: f64,
}

impl Shift {
    fn between(source: Hls, target: Hls) -> Self {
        Self {
            source_hue: source.hue,
            hue: (target.hue - source.hue + 0.5).rem_euclid(1.0) - 0.5,
            saturation_ratio: target.saturation / source.saturation,
            lightness: target.lightness - source.lightness,
        }
    }

    /// The shift at `hue`, interpolated between the anchors either side of it
    /// on the hue circle. `anchors` is sorted by source hue.
    fn interpolated(anchors: &[Shift], hue: f64) -> Self {
        for (index, upper) in anchors.iter().enumerate() {
            let lower = anchors[(index + anchors.len() - 1) % anchors.len()];
            let span = (upper.source_hue - lower.source_hue).rem_euclid(1.0);
            let offset = (hue - lower.source_hue).rem_euclid(1.0);
            if offset <= span {
                let fraction = offset / span;
                let blend = |from: f64, to: f64| from * (1.0 - fraction) + to * fraction;
                return Self {
                    source_hue: hue,
                    hue: blend(lower.hue, upper.hue),
                    saturation_ratio: blend(lower.saturation_ratio, upper.saturation_ratio),
                    lightness: blend(lower.lightness, upper.lightness),
                };
            }
        }
        unreachable!("the anchors go all the way round the hue circle")
    }

    fn apply(self, source: Hls) -> Colour {
        Colour::from_hls(Hls {
            hue: (source.hue + self.hue).rem_euclid(1.0),
            lightness: source.lightness + self.lightness,
            saturation: (source.saturation * self.saturation_ratio).min(1.0),
        })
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
        for name in ColourName::DERIVED {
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
    fn names_round_trip() {
        for name in ColourName::ALL {
            assert_eq!(ColourName::from_name(name.as_str()), Some(name));
        }
        assert_eq!(ColourName::from_name("magenta"), None);
    }
}
