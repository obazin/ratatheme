//! One colour, as the hex value every target writes, with the two colour
//! models ratatheme computes in: HLS (`hls`), which derivation uses, and
//! OKLCH (`oklch`), which editing uses so that a lightness step looks the
//! same on every hue.
//!
//! The hex value is never converted between colour spaces. Rex reads both its
//! theme colours and the colours programs send as Display P3, and Ghostty does
//! too with `window-colorspace = display-p3`, so the same hex value looks the
//! same in every target (README.md, "Colour space"): the maths here treats the
//! numbers with the sRGB transfer curve, which Display P3 shares.

mod hls;
mod oklch;

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

pub use hls::Hls;
pub use oklch::{Channel, Oklch};

/// A colour with 8 bits per channel.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Colour {
    pub red: u8,
    pub green: u8,
    pub blue: u8,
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

    /// The channels in 0..=1.
    fn channels(self) -> [f64; 3] {
        [self.red, self.green, self.blue].map(|channel| f64::from(channel) / 255.0)
    }

    /// The colour of channels in 0..=1, clamped. Rounds the way Python's
    /// `round` does, so derived colours match the values first computed with
    /// Python.
    fn from_channels(channels: [f64; 3]) -> Self {
        let [red, green, blue] =
            channels.map(|channel| (channel.clamp(0.0, 1.0) * 255.0).round_ties_even() as u8);
        Self::new(red, green, blue)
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

    pub(super) fn colour(text: &str) -> Colour {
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
    fn mix_blends_each_channel() {
        // Catppuccin's find highlight: 30 % sky over base.
        assert_eq!(
            colour("#1e1e2e").mix(colour("#89dceb"), 0.3),
            colour("#3e5767")
        );
    }
}
