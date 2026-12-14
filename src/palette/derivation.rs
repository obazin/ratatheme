//! The derivation that fills in the colours a terminal theme has no slot for,
//! each shifted from Catppuccin Mocha the way its neighbours were. Each rule
//! names the colours it computes; every other colour is an anchor it reads.

use super::{ColourName, Palette};
use crate::colour::{Colour, Hls};

/// The terminal accents whose shifts the in-between accents follow.
const ANCHOR_ACCENTS: [ColourName; 6] = [
    ColourName::Red,
    ColourName::Yellow,
    ColourName::Green,
    ColourName::Teal,
    ColourName::Blue,
    ColourName::Pink,
];

/// Take the hue shift, saturation ratio and lightness change of the two
/// anchor accents on either side of them in Mocha's hue circle, weighted by
/// how close they sit.
const IN_BETWEEN_ACCENTS: [ColourName; 7] = [
    ColourName::Flamingo,
    ColourName::Maroon,
    ColourName::Peach,
    ColourName::Mauve,
    ColourName::Sky,
    ColourName::Sapphire,
    ColourName::Lavender,
];

/// Spaced evenly from surface2 to subtext0.
const OVERLAYS: [(ColourName, f64); 3] = [
    (ColourName::Overlay0, 0.25),
    (ColourName::Overlay1, 0.5),
    (ColourName::Overlay2, 0.75),
];

/// Halfway from base to surface1.
const MIDDLE_SURFACE: ColourName = ColourName::Surface0;

/// Darkened from base by Mocha's lightness steps.
const DARKER_BACKGROUNDS: [ColourName; 2] = [ColourName::Mantle, ColourName::Crust];

pub fn is_derived(name: ColourName) -> bool {
    IN_BETWEEN_ACCENTS.contains(&name)
        || OVERLAYS.iter().any(|(overlay, _)| *overlay == name)
        || name == MIDDLE_SURFACE
        || DARKER_BACKGROUNDS.contains(&name)
}

/// `palette` with every derived colour recomputed from its anchors.
pub fn derive(palette: &Palette) -> Palette {
    let mut derived = *palette;
    follow_anchor_accents(palette, &mut derived);
    space_overlays(palette, &mut derived);
    derived[MIDDLE_SURFACE] = palette[ColourName::Base].mix(palette[ColourName::Surface1], 0.5);
    darken_backgrounds(palette, &mut derived);
    derived
}

fn follow_anchor_accents(palette: &Palette, derived: &mut Palette) {
    let reference = Palette::CATPPUCCIN_MOCHA;
    let mut anchors: Vec<Shift> = ANCHOR_ACCENTS
        .into_iter()
        .map(|name| Shift::between(reference[name].to_hls(), palette[name].to_hls()))
        .collect();
    anchors.sort_by(|first, second| first.source_hue.total_cmp(&second.source_hue));
    for name in IN_BETWEEN_ACCENTS {
        let source = reference[name].to_hls();
        derived[name] = Shift::interpolated(&anchors, source.hue).apply(source);
    }
}

fn space_overlays(palette: &Palette, derived: &mut Palette) {
    for (name, fraction) in OVERLAYS {
        derived[name] = palette[ColourName::Surface2].mix(palette[ColourName::Subtext0], fraction);
    }
}

fn darken_backgrounds(palette: &Palette, derived: &mut Palette) {
    let reference = Palette::CATPPUCCIN_MOCHA;
    let base = palette[ColourName::Base].to_hls();
    for name in DARKER_BACKGROUNDS {
        let step =
            reference[ColourName::Base].to_hls().lightness - reference[name].to_hls().lightness;
        derived[name] = Colour::from_hls(Hls {
            lightness: base.lightness - step,
            ..base
        });
    }
}

/// How one colour moved away from its Catppuccin Mocha counterpart.
#[derive(Clone, Copy, Debug)]
struct Shift {
    /// The Mocha colour's hue.
    source_hue: f64,
    hue_shift: f64,
    saturation_ratio: f64,
    lightness_change: f64,
}

impl Shift {
    fn between(source: Hls, target: Hls) -> Self {
        Self {
            source_hue: source.hue,
            hue_shift: (target.hue - source.hue + 0.5).rem_euclid(1.0) - 0.5,
            saturation_ratio: target.saturation / source.saturation,
            lightness_change: target.lightness - source.lightness,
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
                return lower.blended(upper, hue, offset / span);
            }
        }
        unreachable!("the anchors go all the way round the hue circle")
    }

    /// The shift `fraction` of the way from `self` to `other`, at `hue`.
    fn blended(&self, other: &Shift, hue: f64, fraction: f64) -> Self {
        let blend = |from: f64, to: f64| from * (1.0 - fraction) + to * fraction;
        Self {
            source_hue: hue,
            hue_shift: blend(self.hue_shift, other.hue_shift),
            saturation_ratio: blend(self.saturation_ratio, other.saturation_ratio),
            lightness_change: blend(self.lightness_change, other.lightness_change),
        }
    }

    fn apply(self, source: Hls) -> Colour {
        Colour::from_hls(Hls {
            hue: (source.hue + self.hue_shift).rem_euclid(1.0),
            lightness: source.lightness + self.lightness_change,
            saturation: (source.saturation * self.saturation_ratio).min(1.0),
        })
    }
}
