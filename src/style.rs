//! Every ratatui colour and style. The interface takes its own colours from
//! the theme being edited, so the window itself previews the palette.

use ratatui::style::{Color, Modifier, Style};

use crate::colour::Colour;
use crate::palette::{ColourName, Palette};

pub fn colour(value: Colour) -> Color {
    Color::Rgb(value.red, value.green, value.blue)
}

/// The interface's styles, drawn from the edited theme's palette.
#[derive(Clone, Copy, Debug)]
pub struct Chrome {
    palette: Palette,
}

impl Chrome {
    pub fn new(palette: &Palette) -> Self {
        Self { palette: *palette }
    }

    fn take(&self, name: ColourName) -> Color {
        colour(self.palette[name])
    }

    pub fn base(&self) -> Style {
        Style::new()
            .fg(self.take(ColourName::Text))
            .bg(self.take(ColourName::Base))
    }

    pub fn bar(&self) -> Style {
        Style::new()
            .fg(self.take(ColourName::Subtext1))
            .bg(self.take(ColourName::Mantle))
    }

    pub fn border(&self) -> Style {
        Style::new().fg(self.take(ColourName::Surface2))
    }

    pub fn title(&self) -> Style {
        Style::new()
            .fg(self.take(ColourName::Lavender))
            .add_modifier(Modifier::BOLD)
    }

    pub fn dim(&self) -> Style {
        Style::new().fg(self.take(ColourName::Overlay1))
    }

    pub fn selected(&self) -> Style {
        Style::new()
            .bg(self.take(ColourName::Surface0))
            .add_modifier(Modifier::BOLD)
    }

    pub fn accent(&self) -> Style {
        Style::new()
            .fg(self.take(ColourName::Blue))
            .add_modifier(Modifier::BOLD)
    }

    /// What the keyboard acts on: the focused component or field.
    pub fn emphasis(&self) -> Style {
        Style::new()
            .fg(self.take(ColourName::Base))
            .bg(self.take(ColourName::Blue))
            .add_modifier(Modifier::BOLD)
    }

    /// A text field's well.
    pub fn field(&self) -> Style {
        Style::new()
            .fg(self.take(ColourName::Text))
            .bg(self.take(ColourName::Surface0))
    }

    pub fn modified(&self) -> Style {
        Style::new().fg(self.take(ColourName::Peach))
    }

    pub fn success(&self) -> Style {
        Style::new().fg(self.take(ColourName::Green))
    }

    pub fn error(&self) -> Style {
        Style::new()
            .fg(self.take(ColourName::Red))
            .add_modifier(Modifier::BOLD)
    }

    pub fn key(&self) -> Style {
        Style::new().fg(self.take(ColourName::Mauve))
    }
}

/// A block of `value`'s colour, for swatches.
pub fn swatch(value: Colour) -> Style {
    Style::new().bg(colour(value))
}

/// A terminal text style: a foreground, optionally bold, on an optional background.
pub fn terminal_text(foreground: Colour, background: Option<Colour>, bold: bool) -> Style {
    let mut style = Style::new().fg(colour(foreground));
    if let Some(background) = background {
        style = style.bg(colour(background));
    }
    if bold {
        style = style.add_modifier(Modifier::BOLD);
    }
    style
}

/// A style from a syntect style's foreground and font style.
pub fn highlighted(foreground: Colour, bold: bool, italic: bool, underline: bool) -> Style {
    let mut style = Style::new().fg(colour(foreground));
    for (wanted, modifier) in [
        (bold, Modifier::BOLD),
        (italic, Modifier::ITALIC),
        (underline, Modifier::UNDERLINED),
    ] {
        if wanted {
            style = style.add_modifier(modifier);
        }
    }
    style
}
