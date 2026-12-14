//! One colour, as the hex value every target writes, with the two colour
//! models ratatheme computes in: HLS, which derivation uses, and OKLCH, which
//! editing uses so that a lightness step looks the same on every hue.
//!
//! The hex value is never converted between colour spaces. Rex reads both its
//! theme colours and the colours programs send as Display P3, so the same hex
//! value looks the same in every target: the maths here treats the numbers
//! with the sRGB transfer curve, which Display P3 shares.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// A colour with 8 bits per channel.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Colour {
    pub red: u8,
    pub green: u8,
    pub blue: u8,
}

/// A colour in the HLS model of Python's `colorsys`, every component in 0..=1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hls {
    pub hue: f64,
    pub lightness: f64,
    pub saturation: f64,
}

/// A colour in OKLCH: perceived lightness 0..=1, chroma from 0 (grey) up to
/// about 0.37, and hue in degrees.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Oklch {
    pub lightness: f64,
    pub chroma: f64,
    pub hue: f64,
}

impl Colour {
    pub const fn new(red: u8, green: u8, blue: u8) -> Self {
        Self { red, green, blue }
    }

    /// Parses `#rrggbb`, with or without the `#`, in either case.
    pub fn from_hex(text: &str) -> Option<Self> {
        let digits = text.strip_prefix('#').unwrap_or(text);
        if digits.len() != 6
            || !digits
                .chars()
                .all(|character| character.is_ascii_hexdigit())
        {
            return None;
        }
        let channel = |start: usize| u8::from_str_radix(&digits[start..start + 2], 16).ok();
        Some(Self::new(channel(0)?, channel(2)?, channel(4)?))
    }

    /// `#rrggbb` in lower case.
    pub fn to_hex(self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.red, self.green, self.blue)
    }

    fn channels(self) -> [f64; 3] {
        [self.red, self.green, self.blue].map(|channel| f64::from(channel) / 255.0)
    }

    /// Rounds the way Python's `round` does, so derived colours match the
    /// values first computed with Python.
    fn from_channels(channels: [f64; 3]) -> Self {
        let [red, green, blue] =
            channels.map(|channel| (channel.clamp(0.0, 1.0) * 255.0).round_ties_even() as u8);
        Self::new(red, green, blue)
    }

    /// Each channel `fraction` of the way from `self` to `other`.
    pub fn mix(self, other: Self, fraction: f64) -> Self {
        let blend = |from: u8, to: u8| {
            (f64::from(from) * (1.0 - fraction) + f64::from(to) * fraction).round_ties_even() as u8
        };
        Self::new(
            blend(self.red, other.red),
            blend(self.green, other.green),
            blend(self.blue, other.blue),
        )
    }

    /// The HLS of Python's `colorsys.rgb_to_hls`.
    pub fn to_hls(self) -> Hls {
        let [red, green, blue] = self.channels();
        let maximum = red.max(green).max(blue);
        let minimum = red.min(green).min(blue);
        let lightness = (maximum + minimum) / 2.0;
        if maximum == minimum {
            return Hls {
                hue: 0.0,
                lightness,
                saturation: 0.0,
            };
        }
        let range = maximum - minimum;
        let saturation = if lightness <= 0.5 {
            range / (maximum + minimum)
        } else {
            range / (2.0 - maximum - minimum)
        };
        let red_distance = (maximum - red) / range;
        let green_distance = (maximum - green) / range;
        let blue_distance = (maximum - blue) / range;
        let hue = if red == maximum {
            blue_distance - green_distance
        } else if green == maximum {
            2.0 + red_distance - blue_distance
        } else {
            4.0 + green_distance - red_distance
        };
        Hls {
            hue: (hue / 6.0).rem_euclid(1.0),
            lightness,
            saturation,
        }
    }

    /// The colour of Python's `colorsys.hls_to_rgb`, channels clamped.
    pub fn from_hls(hls: Hls) -> Self {
        let Hls {
            hue,
            lightness,
            saturation,
        } = hls;
        if saturation == 0.0 {
            return Self::from_channels([lightness; 3]);
        }
        let upper = if lightness <= 0.5 {
            lightness * (1.0 + saturation)
        } else {
            lightness + saturation - lightness * saturation
        };
        let lower = 2.0 * lightness - upper;
        let channel = |offset: f64| {
            let position = (hue + offset).rem_euclid(1.0);
            if position < 1.0 / 6.0 {
                lower + (upper - lower) * position * 6.0
            } else if position < 0.5 {
                upper
            } else if position < 2.0 / 3.0 {
                lower + (upper - lower) * (2.0 / 3.0 - position) * 6.0
            } else {
                lower
            }
        };
        Self::from_channels([channel(1.0 / 3.0), channel(0.0), channel(-1.0 / 3.0)])
    }

    pub fn to_oklch(self) -> Oklch {
        let [red, green, blue] = self.channels().map(to_linear);
        let long =
            (0.412_221_470_8 * red + 0.536_332_536_3 * green + 0.051_445_992_9 * blue).cbrt();
        let medium =
            (0.211_903_498_2 * red + 0.680_699_545_1 * green + 0.107_396_956_6 * blue).cbrt();
        let short =
            (0.088_302_461_9 * red + 0.281_718_837_6 * green + 0.629_978_700_5 * blue).cbrt();
        let lightness = 0.210_454_255_3 * long + 0.793_617_785_0 * medium - 0.004_072_046_8 * short;
        let a = 1.977_998_495_1 * long - 2.428_592_205_0 * medium + 0.450_593_709_9 * short;
        let b = 0.025_904_037_1 * long + 0.782_771_766_2 * medium - 0.808_675_766_0 * short;
        Oklch {
            lightness,
            chroma: a.hypot(b),
            hue: b.atan2(a).to_degrees().rem_euclid(360.0),
        }
    }

    /// The colour of `oklch`, its chroma lowered until it fits in the gamut,
    /// so an edit never shifts the hue by clipping a channel.
    pub fn from_oklch(oklch: Oklch) -> Self {
        let fitted = oklch.fitted();
        Self::from_channels(
            oklch_channels(fitted.lightness, fitted.chroma, fitted.hue)
                .unwrap_or([fitted.lightness; 3]),
        )
    }
}

impl Oklch {
    /// The colour with its lightness clamped and its chroma lowered until it
    /// fits in the gamut; unchanged when it already fits.
    pub fn fitted(self) -> Self {
        let lightness = self.lightness.clamp(0.0, 1.0);
        let chroma = self.chroma.max(0.0);
        if oklch_channels(lightness, chroma, self.hue).is_some() {
            return Self {
                lightness,
                chroma,
                ..self
            };
        }
        let (mut inside, mut outside) = (0.0, chroma);
        for _ in 0..24 {
            let middle = (inside + outside) / 2.0;
            if oklch_channels(lightness, middle, self.hue).is_some() {
                inside = middle;
            } else {
                outside = middle;
            }
        }
        Self {
            lightness,
            chroma: inside,
            ..self
        }
    }
}

/// One of the three OKLCH components, which the editor changes one at a time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Channel {
    Lightness,
    Chroma,
    Hue,
}

impl Channel {
    pub const ALL: [Self; 3] = [Self::Lightness, Self::Chroma, Self::Hue];

    /// `oklch` with this component moved by `amount`, kept in its range.
    pub fn adjust(self, oklch: Oklch, amount: f64) -> Oklch {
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

    /// The component `offset` places along, wrapping around.
    pub fn cycled(self, offset: isize) -> Self {
        let index = Self::ALL
            .iter()
            .position(|channel| *channel == self)
            .unwrap_or(0) as isize;
        let count = Self::ALL.len() as isize;
        Self::ALL[(index + offset).rem_euclid(count) as usize]
    }
}

/// The encoded channels of an OKLCH colour, or `None` when one falls outside
/// 0..=1 by more than rounding.
fn oklch_channels(lightness: f64, chroma: f64, hue: f64) -> Option<[f64; 3]> {
    let (a, b) = (
        chroma * hue.to_radians().cos(),
        chroma * hue.to_radians().sin(),
    );
    let long = (lightness + 0.396_337_777_4 * a + 0.215_803_757_3 * b).powi(3);
    let medium = (lightness - 0.105_561_345_8 * a - 0.063_854_172_8 * b).powi(3);
    let short = (lightness - 0.089_484_177_5 * a - 1.291_485_548_0 * b).powi(3);
    let linear = [
        4.076_741_662_1 * long - 3.307_711_591_3 * medium + 0.230_969_929_2 * short,
        -1.268_438_004_6 * long + 2.609_757_401_1 * medium - 0.341_319_396_5 * short,
        -0.004_196_086_3 * long - 0.703_418_614_7 * medium + 1.707_614_701_0 * short,
    ];
    const TOLERANCE: f64 = 0.5 / 255.0;
    if linear
        .iter()
        .any(|channel| !(-TOLERANCE..=1.0 + TOLERANCE).contains(channel))
    {
        return None;
    }
    Some(linear.map(from_linear))
}

fn to_linear(channel: f64) -> f64 {
    if channel <= 0.040_45 {
        channel / 12.92
    } else {
        ((channel + 0.055) / 1.055).powf(2.4)
    }
}

fn from_linear(channel: f64) -> f64 {
    let channel = channel.clamp(0.0, 1.0);
    if channel <= 0.003_130_8 {
        channel * 12.92
    } else {
        1.055 * channel.powf(1.0 / 2.4) - 0.055
    }
}

impl fmt::Display for Colour {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.to_hex())
    }
}

impl FromStr for Colour {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Self::from_hex(text).ok_or_else(|| format!("`{text}` is not a #rrggbb colour"))
    }
}

impl Serialize for Colour {
    fn serialize<Output: Serializer>(
        &self,
        serializer: Output,
    ) -> Result<Output::Ok, Output::Error> {
        serializer.serialize_str(&self.to_hex())
    }
}

impl<'de> Deserialize<'de> for Colour {
    fn deserialize<Input: Deserializer<'de>>(deserializer: Input) -> Result<Self, Input::Error> {
        let text = String::deserialize(deserializer)?;
        text.parse().map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn colour(text: &str) -> Colour {
        Colour::from_hex(text).unwrap()
    }

    #[test]
    fn hex_round_trips_and_rejects_malformed_values() {
        assert_eq!(colour("#1D1F2E").to_hex(), "#1d1f2e");
        assert_eq!(colour("86b8fa"), Colour::new(0x86, 0xb8, 0xfa));
        for malformed in ["#12345", "#1234567", "#gggggg", ""] {
            assert_eq!(Colour::from_hex(malformed), None, "{malformed}");
        }
    }

    #[test]
    fn hls_matches_python_colorsys() {
        // colorsys.rgb_to_hls(0xee/255, 0x8e/255, 0xa8/255)
        let hls = colour("#ee8ea8").to_hls();
        assert!((hls.hue - 0.954_861_111).abs() < 1e-6, "{hls:?}");
        assert!((hls.lightness - 0.745_098_039).abs() < 1e-6, "{hls:?}");
        assert!((hls.saturation - 0.738_461_538).abs() < 1e-6, "{hls:?}");
        assert_eq!(Colour::from_hls(hls), colour("#ee8ea8"));
        assert_eq!(
            Colour::from_hls(colour("#808080").to_hls()),
            colour("#808080")
        );
    }

    #[test]
    fn oklch_round_trips_every_theme_colour() {
        for text in [
            "#1d1f2e", "#ee8ea8", "#a3e8a1", "#f4e7ab", "#86b8fa", "#ffffff", "#000000",
        ] {
            assert_eq!(
                Colour::from_oklch(colour(text).to_oklch()),
                colour(text),
                "{text}"
            );
        }
    }

    #[test]
    fn out_of_gamut_oklch_keeps_its_hue_by_losing_chroma() {
        let blue = colour("#86b8fa").to_oklch();
        let pushed = Colour::from_oklch(Oklch {
            chroma: blue.chroma + 0.3,
            ..blue
        })
        .to_oklch();
        assert!(
            (pushed.hue - blue.hue).abs() < 2.0,
            "{blue:?} became {pushed:?}"
        );
        assert!(pushed.chroma > blue.chroma);
    }

    #[test]
    fn mix_blends_each_channel() {
        // Catppuccin's find highlight: 30 % sky over base.
        assert_eq!(
            colour("#1e1e2e").mix(colour("#89dceb"), 0.3),
            colour("#3e5767")
        );
    }
}
