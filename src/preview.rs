//! The previews: a Rust file and a Markdown file highlighted as bat shows
//! them, with the bat theme the bat target writes, and an `ls -lah --color`
//! listing in the terminal's colours.

use std::io::Cursor;

use ratatui::text::{Line, Span};
use syntect::easy::HighlightLines;
use syntect::highlighting::{FontStyle, Theme as SyntectTheme, ThemeSet};
use syntect::parsing::SyntaxSet;
use syntect::util::LinesWithEndings;

use crate::colour::Colour;
use crate::style::{self, swatch};
use crate::targets::render_bat_theme;
use crate::theme::Theme;

const RUST_SAMPLE: &str = include_str!("../samples/preview.rs");
const MARKDOWN_SAMPLE: &str = include_str!("../samples/preview.md");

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
pub struct Previews {
    syntaxes: SyntaxSet,
    last: Option<(Theme, PreviewKind, Preview)>,
}

impl Default for Previews {
    fn default() -> Self {
        Self {
            syntaxes: SyntaxSet::load_defaults_newlines(),
            last: None,
        }
    }
}

impl Previews {
    pub fn render(&mut self, theme: &Theme, kind: PreviewKind) -> &Preview {
        let current = matches!(&self.last, Some((last_theme, last_kind, _)) if last_theme == theme && *last_kind == kind);
        if !current {
            let preview = match kind {
                PreviewKind::Rust => self.highlight(theme, RUST_SAMPLE, "rs"),
                PreviewKind::Markdown => self.highlight(theme, MARKDOWN_SAMPLE, "md"),
                PreviewKind::Listing => listing(theme),
            };
            self.last = Some((theme.clone(), kind, preview));
        }
        &self.last.as_ref().expect("set above").2
    }

    fn highlight(&self, theme: &Theme, source: &str, extension: &str) -> Preview {
        let bat_theme = ThemeSet::load_from_reader(&mut Cursor::new(render_bat_theme(theme)))
            .expect("the bat target writes a theme syntect reads");
        let syntax = self
            .syntaxes
            .find_syntax_by_extension(extension)
            .unwrap_or_else(|| self.syntaxes.find_syntax_plain_text());
        let mut highlighter = HighlightLines::new(syntax, &bat_theme);
        let lines = LinesWithEndings::from(source)
            .map(
                |line| match highlighter.highlight_line(line, &self.syntaxes) {
                    Ok(regions) => Line::from(
                        regions
                            .into_iter()
                            .map(|(region_style, text)| {
                                let foreground = region_style.foreground;
                                let font = region_style.font_style;
                                Span::styled(
                                    text.trim_end_matches('\n').to_owned(),
                                    style::highlighted(
                                        Colour::from(foreground),
                                        font.contains(FontStyle::BOLD),
                                        font.contains(FontStyle::ITALIC),
                                        font.contains(FontStyle::UNDERLINE),
                                    ),
                                )
                            })
                            .collect::<Vec<_>>(),
                    ),
                    Err(_) => Line::raw(line.trim_end_matches('\n').to_owned()),
                },
            )
            .collect();
        Preview {
            lines,
            background: background_of(&bat_theme, theme),
        }
    }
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

/// What a file's name looks like in GNU `ls --color` with no `LS_COLORS`.
#[derive(Clone, Copy)]
enum Entry {
    Directory,
    /// Writable by others: blue on green.
    SharedDirectory,
    /// Sticky and writable by others: black on green.
    StickyDirectory,
    File,
    Executable,
    Archive,
    Image,
    Audio,
    /// A link to a directory: cyan, the target in blue.
    LinkToDirectory,
    /// A link whose target is missing: red on black.
    BrokenLink,
}

const LISTING: [(&str, &str, &str, &str, Entry, &str); 15] = [
    (
        "drwxr-xr-x",
        "12",
        "384",
        "Dec 14 09:12",
        Entry::Directory,
        ".",
    ),
    (
        "drwxr-xr-x",
        "31",
        "992",
        "Dec 13 18:40",
        Entry::Directory,
        "..",
    ),
    (
        "drwxr-xr-x",
        "14",
        "448",
        "Dec 14 09:12",
        Entry::Directory,
        ".git",
    ),
    (
        "-rw-r--r--",
        "1",
        "120",
        "Dec 12 10:03",
        Entry::File,
        ".gitignore",
    ),
    (
        "-rw-r--r--",
        "1",
        "42K",
        "Dec 14 09:10",
        Entry::File,
        "Cargo.lock",
    ),
    (
        "-rw-r--r--",
        "1",
        "812",
        "Dec 14 09:02",
        Entry::File,
        "Cargo.toml",
    ),
    (
        "-rw-r--r--",
        "1",
        "7.1K",
        "Dec 13 21:56",
        Entry::File,
        "README.md",
    ),
    (
        "-rwxr-xr-x",
        "1",
        "2.3K",
        "Dec 11 16:20",
        Entry::Executable,
        "install.sh",
    ),
    (
        "lrwxr-xr-x",
        "1",
        "61",
        "Dec 14 08:55",
        Entry::LinkToDirectory,
        "result",
    ),
    (
        "lrwxr-xr-x",
        "1",
        "12",
        "Dec  7 10:00",
        Entry::BrokenLink,
        "old-link",
    ),
    (
        "-rw-r--r--",
        "1",
        "512K",
        "Dec 10 11:47",
        Entry::Archive,
        "release.tar.gz",
    ),
    (
        "-rw-r--r--",
        "1",
        "318K",
        "Dec  9 14:02",
        Entry::Image,
        "screenshot.png",
    ),
    (
        "-rw-r--r--",
        "1",
        "4.4M",
        "Dec  8 20:31",
        Entry::Audio,
        "sample.flac",
    ),
    (
        "drwxrwxrwx",
        "3",
        "96",
        "Dec  6 12:00",
        Entry::SharedDirectory,
        "shared",
    ),
    (
        "drwxrwxrwt",
        "5",
        "160",
        "Dec 14 09:00",
        Entry::StickyDirectory,
        "tmp",
    ),
];

fn listing(theme: &Theme) -> Preview {
    let terminal = theme.terminal();
    let ansi = terminal.ansi;
    let plain = style::terminal_text(terminal.foreground, None, false);
    let mut lines = vec![
        Line::from(vec![
            Span::styled("$ ", style::terminal_text(ansi[2], None, true)),
            Span::styled("ls -lah --color", plain),
        ]),
        Line::styled("total 1.2M", plain),
    ];
    for (permissions, links, size, date, entry, name) in LISTING {
        let mut spans = vec![Span::styled(
            format!("{permissions} {links:>3} user staff {size:>5} {date} "),
            plain,
        )];
        let name_style = match entry {
            Entry::Directory => style::terminal_text(ansi[4], None, true),
            Entry::SharedDirectory => style::terminal_text(ansi[4], Some(ansi[2]), false),
            Entry::StickyDirectory => style::terminal_text(ansi[0], Some(ansi[2]), false),
            Entry::File => plain,
            Entry::Executable => style::terminal_text(ansi[2], None, true),
            Entry::Archive => style::terminal_text(ansi[1], None, true),
            Entry::Image => style::terminal_text(ansi[5], None, true),
            Entry::Audio => style::terminal_text(ansi[6], None, false),
            Entry::LinkToDirectory => style::terminal_text(ansi[6], None, true),
            Entry::BrokenLink => style::terminal_text(ansi[1], Some(ansi[0]), true),
        };
        spans.push(Span::styled(name.to_owned(), name_style));
        match entry {
            Entry::LinkToDirectory => {
                spans.push(Span::styled(" -> ", plain));
                spans.push(Span::styled(
                    "/nix/store/9x2k…-ratatheme-0.1.0",
                    style::terminal_text(ansi[4], None, true),
                ));
            }
            Entry::BrokenLink => {
                spans.push(Span::styled(" -> ", plain));
                spans.push(Span::styled("missing-file", plain));
            }
            _ => {}
        }
        lines.push(Line::from(spans));
    }
    lines.push(Line::raw(""));
    lines.push(Line::styled(
        "The 16 terminal colours, normal then bright:",
        plain,
    ));
    for row in [&ansi[..8], &ansi[8..]] {
        lines.push(Line::from(
            row.iter()
                .map(|colour| Span::styled("      ", swatch(*colour)))
                .flat_map(|block| [block, Span::raw(" ")])
                .collect::<Vec<_>>(),
        ));
    }
    Preview {
        lines,
        background: terminal.background,
    }
}

#[cfg(test)]
mod tests {
    use ratatui::style::{Color, Modifier};

    use super::*;
    use crate::palette::ColourName;
    use crate::theme::tests::antarctic_night;

    fn span_containing<'a>(preview: &'a Preview, text: &str) -> &'a Span<'static> {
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

    #[test]
    fn the_listing_uses_the_terminal_colours() {
        let theme = antarctic_night();
        let ansi = theme.terminal().ansi;
        let preview = listing(&theme);
        assert_eq!(preview.background, theme.palette[ColourName::Base]);
        let directory = span_containing(&preview, ".git");
        assert_eq!(directory.style.fg, Some(style::colour(ansi[4])));
        assert!(directory.style.add_modifier.contains(Modifier::BOLD));
        let sticky = span_containing(&preview, "tmp");
        assert_eq!(
            (sticky.style.fg, sticky.style.bg),
            (Some(style::colour(ansi[0])), Some(style::colour(ansi[2])))
        );
        assert_eq!(
            span_containing(&preview, "install.sh").style.fg,
            Some(style::colour(ansi[2]))
        );
    }
}
