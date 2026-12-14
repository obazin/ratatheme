//! The previews: a Rust file and a Markdown file highlighted as bat shows
//! them (`highlighting`), and an `ls -lah --color` listing in the terminal's
//! colours (`listing`).

mod highlighting;
mod listing;

use ratatui::text::Line;

use crate::colour::Colour;
use crate::theme::Theme;
use highlighting::Highlighter;
use listing::listing;

const RUST_SAMPLE: &str = include_str!("../../samples/preview.rs");
const MARKDOWN_SAMPLE: &str = include_str!("../../samples/preview.md");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreviewKind {
    Rust,
    Markdown,
    Listing,
}

impl PreviewKind {
    pub const ALL: [Self; 3] = [Self::Rust, Self::Markdown, Self::Listing];

    pub fn label(self) -> &'static str {
        match self {
            Self::Rust => "Rust",
            Self::Markdown => "Markdown",
            Self::Listing => "ls -lah",
        }
    }
}

/// A rendered preview: its lines and the background behind them.
#[derive(Clone, Debug)]
pub struct Preview {
    pub lines: Vec<Line<'static>>,
    pub background: Colour,
}

/// Renders previews, keeping the last one until the theme or kind changes:
/// highlighting re-reads the whole bat theme.
#[derive(Default)]
pub struct Previews {
    highlighter: Highlighter,
    last: Option<(Theme, PreviewKind, Preview)>,
}

impl Previews {
    pub fn render(&mut self, theme: &Theme, kind: PreviewKind) -> &Preview {
        let is_current = matches!(
            &self.last,
            Some((last_theme, last_kind, _)) if last_theme == theme && *last_kind == kind
        );
        if !is_current {
            let preview = match kind {
                PreviewKind::Rust => self.highlighter.highlight(theme, RUST_SAMPLE, "rs"),
                PreviewKind::Markdown => self.highlighter.highlight(theme, MARKDOWN_SAMPLE, "md"),
                PreviewKind::Listing => listing(theme),
            };
            self.last = Some((theme.clone(), kind, preview));
        }
        &self.last.as_ref().expect("set above").2
    }
}

#[cfg(test)]
mod tests {
    use ratatui::style::Color;

    use ratatui::text::Span;

    use super::*;
    use crate::palette::ColourName;
    use crate::style;
    use crate::theme::tests::antarctic_night;

    pub(super) fn span_containing<'a>(preview: &'a Preview, text: &str) -> &'a Span<'static> {
        preview
            .lines
            .iter()
            .flat_map(|line| line.spans.iter())
            .find(|span| span.content.contains(text))
            .unwrap_or_else(|| panic!("no span holds `{text}`"))
    }

    #[test]
    fn rust_is_highlighted_with_the_bat_theme() {
        let theme = antarctic_night();
        let mut previews = Previews::default();
        let preview = previews.render(&theme, PreviewKind::Rust).clone();
        assert_eq!(preview.lines.len(), RUST_SAMPLE.lines().count());
        assert_eq!(preview.background, theme.palette[ColourName::Base]);
        // Catppuccin colours keywords mauve.
        assert_eq!(
            span_containing(&preview, "impl").style.fg,
            Some(style::colour(theme.palette[ColourName::Mauve]))
        );
    }

    #[test]
    fn a_palette_change_renders_again() {
        let mut theme = antarctic_night();
        let mut previews = Previews::default();
        let before = previews.render(&theme, PreviewKind::Rust).clone();
        theme.palette[ColourName::Mauve] = Colour::new(0xff, 0x00, 0x00);
        let after = previews.render(&theme, PreviewKind::Rust);
        assert_eq!(
            span_containing(after, "impl").style.fg,
            Some(Color::Rgb(0xff, 0, 0))
        );
        assert_ne!(
            span_containing(&before, "impl").style.fg,
            Some(Color::Rgb(0xff, 0, 0))
        );
    }

    #[test]
    fn markdown_headings_are_highlighted() {
        let theme = antarctic_night();
        let preview = Previews::default()
            .render(&theme, PreviewKind::Markdown)
            .clone();
        let heading = span_containing(&preview, "Antarctic Night");
        assert_ne!(
            heading.style.fg,
            Some(style::colour(theme.palette[ColourName::Text]))
        );
    }
}
