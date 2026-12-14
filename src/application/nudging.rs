//! The arrow keys' steps in OKLCH, and the full-precision colour they keep.

use super::{Application, StatusKind};
use crate::colour::{Channel, Colour, Oklch};
use crate::palette::ColourName;

/// The colour last nudged or typed, kept at full precision so steps too
/// small to change an 8-bit channel still add up.
#[derive(Clone, Copy, Debug)]
pub(super) struct Adjustment {
    theme: usize,
    name: ColourName,
    /// The channel being nudged; `None` after typing, so the next nudge
    /// undoes on its own.
    channel: Option<Channel>,
    oklch: Oklch,
    result: Colour,
}

/// How far an arrow key moves `channel`: a small step and, with Shift, a
/// large one.
fn step_sizes(channel: Channel) -> (f64, f64) {
    match channel {
        Channel::Lightness => (0.01, 0.05),
        Channel::Chroma => (0.005, 0.02),
        Channel::Hue => (2.0, 10.0),
    }
}

impl Application {
    /// The selected colour's OKLCH, at the precision being edited.
    pub fn selected_oklch(&self) -> Oklch {
        let colour = self.theme().palette[self.selected_colour];
        match self.adjustment {
            Some(adjustment) if self.adjustment_is_current(adjustment) => adjustment.oklch,
            _ => colour.to_oklch(),
        }
    }

    /// Remembers that the selected colour became `result` from `oklch`.
    /// `channel` is the one nudged, or `None` when the colour was typed.
    pub(super) fn remember_adjustment(
        &mut self,
        channel: Option<Channel>,
        oklch: Oklch,
        result: Colour,
    ) {
        self.adjustment = Some(Adjustment {
            theme: self.selected_theme,
            name: self.selected_colour,
            channel,
            oklch,
            result,
        });
    }

    /// Steps the focused channel down (`direction` -1) or up (1).
    pub(super) fn nudge(&mut self, direction: f64, large: bool) {
        let oklch = self.nudged_oklch(direction, large);
        let result = Colour::from_oklch(oklch);
        let name = self.selected_colour;
        // Consecutive steps on one colour and channel undo together.
        let continuing = self.adjustment.is_some_and(|adjustment| {
            self.adjustment_is_current(adjustment) && adjustment.channel == Some(self.channel)
        });
        let edited = self.edited_mut();
        if continuing {
            edited.current.palette[name] = result;
        } else {
            edited.change_palette(|palette| palette[name] = result);
        }
        self.remember_adjustment(Some(self.channel), oklch, result);
    }

    fn nudged_oklch(&mut self, direction: f64, large: bool) -> Oklch {
        let (small_step, large_step) = step_sizes(self.channel);
        let amount = direction * if large { large_step } else { small_step };
        let start = self.selected_oklch();
        match self.channel {
            // Chroma stops at the gamut's edge and steps down from the chroma
            // the colour shows, so no press goes unseen.
            Channel::Chroma => {
                let requested = self.channel.adjust(start.fitted(), amount);
                let fitted = requested.fitted();
                if fitted.chroma < requested.chroma {
                    self.set_status(StatusKind::Information, "Chroma is at the gamut's edge");
                }
                fitted
            }
            // Lightness and hue keep the chroma asked for, so stepping back
            // restores a colour the gamut squeezed on the way.
            Channel::Lightness | Channel::Hue => self.channel.adjust(start, amount),
        }
    }

    /// Whether `adjustment` is about the selected colour as it still is.
    fn adjustment_is_current(&self, adjustment: Adjustment) -> bool {
        adjustment.theme == self.selected_theme
            && adjustment.name == self.selected_colour
            && adjustment.result == self.theme().palette[self.selected_colour]
    }
}

#[cfg(test)]
mod tests {
    use super::super::test_support::{fixture, press};
    use crate::colour::Channel;
    use crate::palette::ColourName;
    use crate::theme::tests::antarctic_night;

    #[test]
    fn arrows_nudge_the_focused_channel_and_undo_restores_it() {
        let mut application = fixture(vec![antarctic_night()]).application;
        press(&mut application, "j");
        assert_eq!(application.selected_colour(), ColourName::Flamingo);
        let before = application.theme().palette[ColourName::Flamingo];
        let lightness = before.to_oklch().lightness;

        press(&mut application, "hhh");
        let after = application.theme().palette[ColourName::Flamingo];
        assert!((application.selected_oklch().lightness - (lightness - 0.03)).abs() < 1e-9);
        assert!(after.to_oklch().lightness < lightness);
        assert!(application.edited().is_modified());

        press(&mut application, "\tl");
        assert_eq!(application.channel(), Channel::Chroma);
        press(&mut application, "u");
        assert_eq!(
            application.theme().palette[ColourName::Flamingo],
            after,
            "the chroma step undoes alone"
        );
        press(&mut application, "u");
        assert_eq!(
            application.theme().palette[ColourName::Flamingo],
            before,
            "the three steps undo together"
        );
        assert!(!application.edited().is_modified());
    }

    #[test]
    fn chroma_stops_at_the_gamut_edge() {
        let mut application = fixture(vec![antarctic_night()]).application;
        press(&mut application, "\t");
        assert_eq!(application.channel(), Channel::Chroma);
        for _ in 0..40 {
            press(&mut application, "L");
        }
        let edge = application.theme().palette[ColourName::Rosewater];
        assert!(application.selected_oklch().chroma < 0.4);
        assert_eq!(
            application.status().unwrap().text,
            "Chroma is at the gamut's edge"
        );
        press(&mut application, "h");
        assert_ne!(
            application.theme().palette[ColourName::Rosewater],
            edge,
            "the first step down shows"
        );
    }
}
