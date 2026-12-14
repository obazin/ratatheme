//! An `ls -lah --color` listing in the terminal's colours, as GNU `ls` shows
//! it with `LS_COLORS` unset, and the 16 colours as swatches.

use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};

use super::Preview;
use crate::colour::Colour;
use crate::style::{colour, swatch};
use crate::theme::{ResolvedTerminal, Theme};

/// What a file's name looks like in GNU `ls --color` with no `LS_COLORS`.
#[derive(Clone, Copy)]
enum FileKind {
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

/// One line of the listing: everything before the name as `ls` prints it,
/// then the name.
struct ListedFile {
    details: &'static str,
    kind: FileKind,
    name: &'static str,
}

const fn file(details: &'static str, kind: FileKind, name: &'static str) -> ListedFile {
    ListedFile {
        details,
        kind,
        name,
    }
}

#[rustfmt::skip]
const LISTING: [ListedFile; 15] = [
    file("drwxr-xr-x  12 user staff   384 Dec 14 09:12", FileKind::Directory, "."),
    file("drwxr-xr-x  31 user staff   992 Dec 13 18:40", FileKind::Directory, ".."),
    file("drwxr-xr-x  14 user staff   448 Dec 14 09:12", FileKind::Directory, ".git"),
    file("-rw-r--r--   1 user staff   120 Dec 12 10:03", FileKind::File, ".gitignore"),
    file("-rw-r--r--   1 user staff   42K Dec 14 09:10", FileKind::File, "Cargo.lock"),
    file("-rw-r--r--   1 user staff   812 Dec 14 09:02", FileKind::File, "Cargo.toml"),
    file("-rw-r--r--   1 user staff  7.1K Dec 13 21:56", FileKind::File, "README.md"),
    file("-rwxr-xr-x   1 user staff  2.3K Dec 11 16:20", FileKind::Executable, "install.sh"),
    file("lrwxr-xr-x   1 user staff    61 Dec 14 08:55", FileKind::LinkToDirectory, "result"),
    file("lrwxr-xr-x   1 user staff    12 Dec  7 10:00", FileKind::BrokenLink, "old-link"),
    file("-rw-r--r--   1 user staff  512K Dec 10 11:47", FileKind::Archive, "release.tar.gz"),
    file("-rw-r--r--   1 user staff  318K Dec  9 14:02", FileKind::Image, "screenshot.png"),
    file("-rw-r--r--   1 user staff  4.4M Dec  8 20:31", FileKind::Audio, "sample.flac"),
    file("drwxrwxrwx   3 user staff    96 Dec  6 12:00", FileKind::SharedDirectory, "shared"),
    file("drwxrwxrwt   5 user staff   160 Dec 14 09:00", FileKind::StickyDirectory, "tmp"),
];

pub fn listing(theme: &Theme) -> Preview {
    let terminal = theme.terminal();
    let plain = text(terminal.foreground, None, false);
    let mut lines = vec![
        Line::from(vec![
            Span::styled("$ ", text(terminal.ansi[2], None, true)),
            Span::styled("ls -lah --color", plain),
        ]),
        Line::styled("total 1.2M", plain),
    ];
    lines.extend(LISTING.iter().map(|file| listed_line(file, &terminal)));
    lines.push(Line::raw(""));
    lines.push(Line::styled(
        "The 16 terminal colours, normal then bright:",
        plain,
    ));
    lines.extend([&terminal.ansi[..8], &terminal.ansi[8..]].map(swatches));
    Preview {
        lines,
        background: terminal.background,
    }
}

fn listed_line(file: &ListedFile, terminal: &ResolvedTerminal) -> Line<'static> {
    let plain = text(terminal.foreground, None, false);
    let mut spans = vec![
        Span::styled(format!("{} ", file.details), plain),
        Span::styled(file.name, name_style(file.kind, terminal)),
    ];
    let link_target = match file.kind {
        FileKind::LinkToDirectory => Some((
            "/nix/store/9x2k…-ratatheme-0.1.0",
            text(terminal.ansi[4], None, true),
        )),
        FileKind::BrokenLink => Some(("missing-file", plain)),
        _ => None,
    };
    if let Some((target, style)) = link_target {
        spans.push(Span::styled(" -> ", plain));
        spans.push(Span::styled(target, style));
    }
    Line::from(spans)
}

fn name_style(kind: FileKind, terminal: &ResolvedTerminal) -> Style {
    let ansi = terminal.ansi;
    match kind {
        FileKind::Directory => text(ansi[4], None, true),
        FileKind::SharedDirectory => text(ansi[4], Some(ansi[2]), false),
        FileKind::StickyDirectory => text(ansi[0], Some(ansi[2]), false),
        FileKind::File => text(terminal.foreground, None, false),
        FileKind::Executable => text(ansi[2], None, true),
        FileKind::Archive => text(ansi[1], None, true),
        FileKind::Image => text(ansi[5], None, true),
        FileKind::Audio => text(ansi[6], None, false),
        FileKind::LinkToDirectory => text(ansi[6], None, true),
        FileKind::BrokenLink => text(ansi[1], Some(ansi[0]), true),
    }
}

/// A row of colour blocks, one per colour.
fn swatches(colours: &[Colour]) -> Line<'static> {
    Line::from(
        colours
            .iter()
            .flat_map(|colour| [Span::styled("      ", swatch(*colour)), Span::raw(" ")])
            .collect::<Vec<_>>(),
    )
}

/// Terminal text: a foreground, optionally bold, on an optional background.
fn text(foreground: Colour, background: Option<Colour>, bold: bool) -> Style {
    let mut style = Style::new().fg(colour(foreground));
    if let Some(background) = background {
        style = style.bg(colour(background));
    }
    if bold {
        style = style.add_modifier(Modifier::BOLD);
    }
    style
}

#[cfg(test)]
mod tests {
    use ratatui::style::Modifier;

    use super::super::tests::span_containing;
    use super::*;
    use crate::palette::ColourName;
    use crate::theme::tests::antarctic_night;

    #[test]
    fn the_listing_uses_the_terminal_colours() {
        let theme = antarctic_night();
        let ansi = theme.terminal().ansi;
        let preview = listing(&theme);
        assert_eq!(preview.background, theme.palette[ColourName::Base]);
        let directory = span_containing(&preview, ".git");
        assert_eq!(directory.style.fg, Some(colour(ansi[4])));
        assert!(directory.style.add_modifier.contains(Modifier::BOLD));
        let sticky = span_containing(&preview, "tmp");
        assert_eq!(
            (sticky.style.fg, sticky.style.bg),
            (Some(colour(ansi[0])), Some(colour(ansi[2])))
        );
        assert_eq!(
            span_containing(&preview, "install.sh").style.fg,
            Some(colour(ansi[2]))
        );
    }
}
