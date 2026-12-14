//! OKLCH, the polar form of OKLab: perceived lightness, chroma and hue.
//! Conversions go from encoded sRGB channels to linear light, through the
//! cone responses (long, medium and short wavelengths) to OKLab, and back.

use super::Colour;

/// A colour in OKLCH: perceived lightness 0..=1, chroma from 0 (grey) up to
/// about 0.37, and hue in degrees.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Oklch {
    pub lightness: f64,
    pub chroma: f64,
    pub hue: f64,
}

/// One of the three OKLCH components, which the editor changes one at a time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Channel {
    Lightness,
    Chroma,
    Hue,
}

type Matrix = [[f64; 3]; 3];

const LINEAR_SRGB_TO_CONES: Matrix = [
    [0.412_221_470_8, 0.536_332_536_3, 0.051_445_992_9],
    [0.211_903_498_2, 0.680_699_545_1, 0.107_396_956_6],
    [0.088_302_461_9, 0.281_718_837_6, 0.629_978_700_5],
];

/// From the cube roots of the cone responses to OKLab's lightness,
/// green–red and blue–yellow axes.
const CONES_TO_OKLAB: Matrix = [
    [0.210_454_255_3, 0.793_617_785_0, -0.004_072_046_8],
    [1.977_998_495_1, -2.428_592_205_0, 0.450_593_709_9],
    [0.025_904_037_1, 0.782_771_766_2, -0.808_675_766_0],
];

const OKLAB_TO_CONES: Matrix = [
    [1.0, 0.396_337_777_4, 0.215_803_757_3],
    [1.0, -0.105_561_345_8, -0.063_854_172_8],
    [1.0, -0.089_484_177_5, -1.291_485_548_0],
];

const CONES_TO_LINEAR_SRGB: Matrix = [
    [4.076_741_662_1, -3.307_711_591_3, 0.230_969_929_2],
    [-1.268_438_004_6, 2.609_757_401_1, -0.341_319_396_5],
    [-0.004_196_086_3, -0.703_418_614_7, 1.707_614_701_0],
];

/// How far outside 0..=1 a linear channel may fall and still round into it.
const GAMUT_TOLERANCE: f64 = 0.5 / 255.0;

impl Colour {
    pub fn to_oklch(self) -> Oklch {
        let linear = self.channels().map(to_linear);
        let cones = multiply(&LINEAR_SRGB_TO_CONES, linear).map(f64::cbrt);
        let [lightness, green_red, blue_yellow] = multiply(&CONES_TO_OKLAB, cones);
        Oklch {
            lightness,
            chroma: green_red.hypot(blue_yellow),
            hue: blue_yellow.atan2(green_red).to_degrees().rem_euclid(360.0),
        }
    }

    /// The colour of `oklch`, its chroma lowered until it fits in the gamut,
    /// so an edit never shifts the hue by clipping a channel.
    pub fn from_oklch(oklch: Oklch) -> Self {
        let channels = oklch
            .fitted()
            .encoded_channels()
            .expect("a fitted colour is in the gamut");
        Self::from_channels(channels)
    }
}

impl Oklch {
    /// The colour with its lightness clamped and its chroma lowered until it
    /// fits in the gamut; unchanged when it already fits. Grey always fits,
    /// so the search keeps a chroma that does.
    pub fn fitted(self) -> Self {
        let clamped = Self {
            lightness: self.lightness.clamp(0.0, 1.0),
            chroma: self.chroma.max(0.0),
            ..self
        };
        if clamped.encoded_channels().is_some() {
            return clamped;
        }
        let with_chroma = |chroma| Self { chroma, ..clamped };
        let (mut inside, mut outside) = (0.0, clamped.chroma);
        for _ in 0..24 {
            let middle = (inside + outside) / 2.0;
            if with_chroma(middle).encoded_channels().is_some() {
                inside = middle;
            } else {
                outside = middle;
            }
        }
        with_chroma(inside)
    }

    /// The encoded sRGB channels, or `None` when one falls outside 0..=1 by
    /// more than rounding.
    fn encoded_channels(self) -> Option<[f64; 3]> {
        let hue = self.hue.to_radians();
        let oklab = [
            self.lightness,
            self.chroma * hue.cos(),
            self.chroma * hue.sin(),
        ];
        let cones = multiply(&OKLAB_TO_CONES, oklab).map(|value| value.powi(3));
        let linear = multiply(&CONES_TO_LINEAR_SRGB, cones);
        let in_gamut = linear
            .iter()
            .all(|channel| (-GAMUT_TOLERANCE..=1.0 + GAMUT_TOLERANCE).contains(channel));
        in_gamut.then(|| linear.map(from_linear))
    }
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

fn multiply(matrix: &Matrix, vector: [f64; 3]) -> [f64; 3] {
    matrix.map(|row| row[0] * vector[0] + row[1] * vector[1] + row[2] * vector[2])
}

/// The sRGB transfer curve, from an encoded channel to linear light.
fn to_linear(channel: f64) -> f64 {
    if channel <= 0.040_45 {
        channel / 12.92
    } else {
        ((channel + 0.055) / 1.055).powf(2.4)
    }
}

/// The sRGB transfer curve, from linear light to an encoded channel.
fn from_linear(channel: f64) -> f64 {
    let channel = channel.clamp(0.0, 1.0);
    if channel <= 0.003_130_8 {
        channel * 12.92
    } else {
        1.055 * channel.powf(1.0 / 2.4) - 0.055
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::colour;
    use super::*;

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
    fn every_grey_fits() {
        for lightness in [0.0, 0.5, 1.0] {
            let grey = Oklch {
                lightness,
                chroma: 0.0,
                hue: 0.0,
            };
            assert_eq!(grey.fitted(), grey);
        }
    }
}
