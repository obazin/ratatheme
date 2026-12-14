//! Source files highlighted as bat shows them: syntect, with the bat theme
//! the bat target writes.

use std::io::Cursor;

use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use syntect::easy::HighlightLines;
use syntect::highlighting::{FontStyle, Style as SyntectStyle, Theme as SyntectTheme, ThemeSet};
use syntect::parsing::SyntaxSet;
use syntect::util::LinesWithEndings;

use super::Preview;
use crate::colour::Colour;
use crate::style::colour;
use crate::targets::render_bat_theme;
use crate::theme::Theme;

/// Highlights source files; loading the syntaxes is slow, so it is done once.
pub struct Highlighter {
    syntaxes: SyntaxSet,
}

impl Default for Highlighter {
    fn default() -> Self {
        Self {
            syntaxes: SyntaxSet::load_defaults_newlines(),
        }
    }
}

impl Highlighter {
    /// `source`, a file with `extension`, highlighted in `theme`.
    pub fn highlight(&self, theme: &Theme, source: &str, extension: &str) -> Preview {
        let bat_theme = ThemeSet::load_from_reader(&mut Cursor::new(render_bat_theme(theme)))
            .expect("the bat target writes a theme syntect reads");
        let syntax = self
            .syntaxes
            .find_syntax_by_extension(extension)
            .unwrap_or_else(|| self.syntaxes.find_syntax_plain_text());
        let mut lines = HighlightLines::new(syntax, &bat_theme);
        let lines = LinesWithEndings::from(source)
            .map(|line| match lines.highlight_line(line, &self.syntaxes) {
                Ok(regions) => Line::from(regions.into_iter().map(region_span).collect::<Vec<_>>()),
                Err(_) => Line::raw(without_newline(line)),
            })
            .collect();
        Preview {
            lines,
            background: background_of(&bat_theme, theme),
        }
    }
}

/// A span of text in its highlighted style.
fn region_span((style, text): (SyntectStyle, &str)) -> Span<'static> {
    Span::styled(without_newline(text), span_style(style))
}

fn span_style(style: SyntectStyle) -> Style {
    let mut span_style = Style::new().fg(colour(Colour::from(style.foreground)));
    for (font_style, modifier) in [
        (FontStyle::BOLD, Modifier::BOLD),
        (FontStyle::ITALIC, Modifier::ITALIC),
        (FontStyle::UNDERLINE, Modifier::UNDERLINED),
    ] {
        if style.font_style.contains(font_style) {
            span_style = span_style.add_modifier(modifier);
        }
    }
    span_style
}

fn without_newline(text: &str) -> String {
    text.trim_end_matches('\n').to_owned()
}

fn background_of(bat_theme: &SyntectTheme, theme: &Theme) -> Colour {
    bat_theme
        .settings
        .background
        .map(Colour::from)
        .unwrap_or(theme.terminal().background)
}

impl From<syntect::highlighting::Color> for Colour {
    fn from(colour: syntect::highlighting::Color) -> Self {
        Self::new(colour.r, colour.g, colour.b)
    }
}
