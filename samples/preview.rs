use std::collections::HashMap;
use std::fmt;

/// A band of the equalizer, in decibels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Band {
    pub frequency: u32,
    pub gain: f64,
}

const GAIN_RANGE: f64 = 12.0;

pub enum Effect<'a> {
    SetGains(Vec<f64>),
    Persist { preset: &'a str, gains: &'a [f64] },
}

impl Band {
    /// Snaps the gain to half a decibel; halves round up.
    pub fn set_gain(&mut self, value: f64) -> Option<Effect<'static>> {
        if value.is_nan() {
            return None;
        }
        self.gain = (value.clamp(-GAIN_RANGE, GAIN_RANGE) * 2.0 + 0.5).floor() / 2.0;
        Some(Effect::SetGains(vec![self.gain]))
    }
}

impl fmt::Display for Band {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{} Hz: {:+.1} dB", self.frequency, self.gain)
    }
}

fn presets() -> HashMap<&'static str, [f64; 3]> {
    HashMap::from([("flat", [0.0; 3]), ("bass", [6.0, 1.5, -2.0])])
}
