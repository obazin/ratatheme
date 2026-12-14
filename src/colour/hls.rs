//! HLS as Python's `colorsys` computes it, which derivation uses so derived
//! colours match the values first computed with Python.

use super::Colour;

/// A colour in the HLS model of Python's `colorsys`, every component in 0..=1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hls {
    pub hue: f64,
    pub lightness: f64,
    pub saturation: f64,
}

impl Colour {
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
        Hls {
            hue: hue_of([red, green, blue], maximum, range),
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
        let channel = |offset: f64| channel_at((hue + offset).rem_euclid(1.0), lower, upper);
        Self::from_channels([channel(1.0 / 3.0), channel(0.0), channel(-1.0 / 3.0)])
    }
}

/// The hue, in 0..1, of channels whose largest is `maximum` and whose spread
/// is `range`.
fn hue_of([red, green, blue]: [f64; 3], maximum: f64, range: f64) -> f64 {
    let red_distance = (maximum - red) / range;
    let green_distance = (maximum - green) / range;
    let blue_distance = (maximum - blue) / range;
    let sixths = if red == maximum {
        blue_distance - green_distance
    } else if green == maximum {
        2.0 + red_distance - blue_distance
    } else {
        4.0 + green_distance - red_distance
    };
    (sixths / 6.0).rem_euclid(1.0)
}

/// One channel's value at `position` round the hue circle, between `lower`
/// and `upper`.
fn channel_at(position: f64, lower: f64, upper: f64) -> f64 {
    if position < 1.0 / 6.0 {
        lower + (upper - lower) * position * 6.0
    } else if position < 0.5 {
        upper
    } else if position < 2.0 / 3.0 {
        lower + (upper - lower) * (2.0 / 3.0 - position) * 6.0
    } else {
        lower
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::colour;
    use super::*;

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
}
