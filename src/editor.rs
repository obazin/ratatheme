//! The selected colour's text fields: one per parameter, typed into and
//! applied one at a time. It knows nothing of themes: `application` applies
//! what it parses.

use crate::colour::{Channel, Colour, Oklch};
use crate::palette::Palette;

/// A parameter of the selected colour, in the order Tab visits them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    Hex,
    Red,
    Green,
    Blue,
    Lightness,
    Chroma,
    Hue,
}

impl Field {
    pub const ALL: [Self; 7] = [
        Self::Hex,
        Self::Red,
        Self::Green,
        Self::Blue,
        Self::Lightness,
        Self::Chroma,
        Self::Hue,
    ];

    fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|field| *field == self)
            .unwrap_or(0)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Hex => "Hex",
            Self::Red => "R",
            Self::Green => "G",
            Self::Blue => "B",
            Self::Lightness => "L",
            Self::Chroma => "C",
            Self::Hue => "H",
        }
    }

    /// The most characters the field holds, which is also its drawn width.
    pub fn width(self) -> usize {
        match self {
            Self::Hex => 7,
            Self::Red | Self::Green | Self::Blue => 3,
            Self::Lightness | Self::Chroma | Self::Hue => 5,
        }
    }

    fn accepts(self, character: char) -> bool {
        match self {
            Self::Hex => character.is_ascii_hexdigit() || character == '#',
            Self::Red | Self::Green | Self::Blue => character.is_ascii_digit(),
            Self::Lightness | Self::Chroma | Self::Hue => {
                character.is_ascii_digit() || character == '.'
            }
        }
    }

    /// The field's text for a colour and its OKLCH at full precision.
    pub fn format(self, colour: Colour, oklch: Oklch) -> String {
        match self {
            Self::Hex => colour.to_hex(),
            Self::Red => colour.red.to_string(),
            Self::Green => colour.green.to_string(),
            Self::Blue => colour.blue.to_string(),
            Self::Lightness => format!("{:.3}", oklch.lightness),
            Self::Chroma => format!("{:.3}", oklch.chroma),
            Self::Hue => format!("{:.1}", oklch.hue),
        }
    }

    /// The colour `text` makes of `colour`, with its OKLCH at full precision.
    pub fn parse(
        self,
        text: &str,
        colour: Colour,
        oklch: Oklch,
    ) -> Result<(Colour, Oklch), String> {
        let channel = |replace: fn(&mut Colour, u8)| {
            let value: u8 = text
                .parse()
                .map_err(|_| format!("`{text}` is not a channel from 0 to 255"))?;
            let mut result = colour;
            replace(&mut result, value);
            Ok((result, result.to_oklch()))
        };
        let number = || {
            text.parse::<f64>()
                .ok()
                .filter(|value| value.is_finite())
                .ok_or_else(|| format!("`{text}` is not a number"))
        };
        // Out of gamut, the colour loses chroma; keeping the fitted value
        // shows the chroma it has, and the arrows step from there.
        let from_oklch = |result: Oklch| {
            let fitted = result.fitted();
            Ok((Colour::from_oklch(fitted), fitted))
        };
        match self {
            Self::Hex => Colour::from_hex(text)
                .map(|result| (result, result.to_oklch()))
                .ok_or_else(|| format!("`{text}` is not a #rrggbb colour")),
            Self::Red => channel(|result, value| result.red = value),
            Self::Green => channel(|result, value| result.green = value),
            Self::Blue => channel(|result, value| result.blue = value),
            Self::Lightness => match number()? {
                lightness if (0.0..=1.0).contains(&lightness) => {
                    from_oklch(Oklch { lightness, ..oklch })
                }
                _ => Err(format!("Lightness `{text}` is not from 0 to 1")),
            },
            Self::Chroma => from_oklch(Oklch {
                chroma: number()?,
                ..oklch
            }),
            Self::Hue => from_oklch(Oklch {
                hue: number()?.rem_euclid(360.0),
                ..oklch
            }),
        }
    }
}

/// The field that shows an OKLCH component.
impl From<Channel> for Field {
    fn from(channel: Channel) -> Self {
        match channel {
            Channel::Lightness => Self::Lightness,
            Channel::Chroma => Self::Chroma,
            Channel::Hue => Self::Hue,
        }
    }
}

/// The fields as typed, and the palette `Esc` returns to.
#[derive(Clone, Debug, PartialEq)]
pub struct Form {
    focused: Field,
    texts: [String; Field::ALL.len()],
    /// The focused field's text is shown selected: the next character
    /// replaces it rather than adding to it.
    selected: bool,
    original: Palette,
}

impl Form {
    pub fn new(focused: Field, colour: Colour, oklch: Oklch, original: Palette) -> Self {
        let mut form = Self {
            focused,
            texts: Default::default(),
            selected: true,
            original,
        };
        form.fill(colour, oklch);
        form
    }

    /// Rewrites every field from the colour.
    pub fn fill(&mut self, colour: Colour, oklch: Oklch) {
        for field in Field::ALL {
            self.texts[field.index()] = field.format(colour, oklch);
        }
    }

    pub fn focused(&self) -> Field {
        self.focused
    }

    pub fn text(&self, field: Field) -> &str {
        &self.texts[field.index()]
    }

    pub fn is_selected(&self) -> bool {
        self.selected
    }

    pub fn original(&self) -> &Palette {
        &self.original
    }

    /// Moves the focus by `offset` fields, wrapping around.
    pub fn move_focus(&mut self, offset: isize) {
        let count = Field::ALL.len() as isize;
        let index = (self.focused.index() as isize + offset).rem_euclid(count) as usize;
        self.focused = Field::ALL[index];
        self.selected = true;
    }

    pub fn type_character(&mut self, character: char) {
        let field = self.focused;
        if !field.accepts(character) {
            return;
        }
        let text = &mut self.texts[field.index()];
        if self.selected {
            text.clear();
            self.selected = false;
        }
        if text.chars().count() < field.width() {
            text.push(character.to_ascii_lowercase());
        }
    }

    pub fn erase(&mut self) {
        self.selected = false;
        self.texts[self.focused.index()].pop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rosewater() -> (Colour, Oklch) {
        let colour = Colour::from_hex("#f0e4d8").unwrap();
        (colour, colour.to_oklch())
    }

    #[test]
    fn the_first_character_replaces_a_selected_field() {
        let (colour, oklch) = rosewater();
        let mut form = Form::new(Field::Red, colour, oklch, Palette::CATPPUCCIN_MOCHA);
        assert_eq!(form.text(Field::Red), "240");
        form.type_character('x');
        assert_eq!(form.text(Field::Red), "240", "letters are refused");
        form.type_character('1');
        form.type_character('2');
        form.type_character('3');
        form.type_character('4');
        assert_eq!(form.text(Field::Red), "123", "three digits at most");
        form.erase();
        assert_eq!(form.text(Field::Red), "12");
        form.move_focus(-2);
        assert_eq!(form.focused(), Field::Hue);
        assert!(form.is_selected());
    }

    #[test]
    fn each_field_parses_into_a_colour() {
        let (colour, oklch) = rosewater();
        let (result, _) = Field::Green.parse("0", colour, oklch).unwrap();
        assert_eq!(result.to_hex(), "#f000d8");
        let (_, result) = Field::Hue.parse("400", colour, oklch).unwrap();
        assert!((result.hue - 40.0).abs() < 1e-9);
        assert_eq!(result.lightness, oklch.lightness);
        let (_, result) = Field::Lightness.parse("0.5", colour, oklch).unwrap();
        assert_eq!(result.lightness, 0.5);
        let (_, result) = Field::Chroma.parse("0.03", colour, oklch).unwrap();
        assert_eq!(result.chroma, 0.03, "a chroma in gamut stays as typed");
        let (result, fitted) = Field::Chroma.parse("9", colour, oklch).unwrap();
        assert!(fitted.chroma < 0.4, "the chroma is the gamut's: {fitted:?}");
        assert_eq!(result, Colour::from_oklch(fitted));
        assert!(Field::Lightness.parse("1.5", colour, oklch).is_err());
        assert!(Field::Red.parse("256", colour, oklch).is_err());
        assert!(Field::Chroma.parse(".", colour, oklch).is_err());
        assert!(Field::Hex.parse("#abc", colour, oklch).is_err());
    }
}
