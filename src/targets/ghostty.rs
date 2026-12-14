//! A Ghostty theme file, which Rex imports too.

use std::fmt::Write as _;

use super::{GeneratedFile, Outcome};
use crate::config::Paths;
use crate::theme::{TerminalRole, Theme};

pub fn files(theme: &Theme, paths: &Paths) -> Vec<GeneratedFile> {
    vec![GeneratedFile {
        path: paths.ghostty_themes.join(&theme.name),
        contents: render(theme),
    }]
}

/// Ghostty cannot be told to reload from outside, so this only says what to do.
pub fn apply(changed: bool) -> Outcome {
    if changed {
        Outcome::Applied("written; reload Ghostty's config to see it".to_owned())
    } else {
        Outcome::Unchanged
    }
}

/// The theme file's contents.
pub fn render(theme: &Theme) -> String {
    let terminal = theme.terminal();
    let mut text = String::new();
    for (number, colour) in terminal.ansi.iter().enumerate() {
        writeln!(text, "palette = {number}={colour}").unwrap();
    }
    for role in TerminalRole::ALL {
        writeln!(text, "{} = {}", key(role), terminal.role(role)).unwrap();
    }
    text
}

/// Ghostty's configuration key for a terminal role.
fn key(role: TerminalRole) -> &'static str {
    match role {
        TerminalRole::Background => "background",
        TerminalRole::Foreground => "foreground",
        TerminalRole::Cursor => "cursor-color",
        TerminalRole::CursorText => "cursor-text",
        TerminalRole::SelectionBackground => "selection-background",
        TerminalRole::SelectionForeground => "selection-foreground",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::tests::antarctic_night;

    #[test]
    fn renders_the_file_rex_imported_antarctic_night_from() {
        let expected = "\
palette = 0=#44485a
palette = 1=#ee8ea8
palette = 2=#a3e8a1
palette = 3=#f4e7ab
palette = 4=#86b8fa
palette = 5=#f0c6e2
palette = 6=#91e7d1
palette = 7=#b6c6da
palette = 8=#565d70
palette = 9=#ee8ea8
palette = 10=#a3e8a1
palette = 11=#f4e7ab
palette = 12=#86b8fa
palette = 13=#f0c6e2
palette = 14=#91e7d1
palette = 15=#a3b0c8
background = #1d1f2e
foreground = #b4c9eb
cursor-color = #f0e4d8
cursor-text = #1d1f2e
selection-background = #565d70
selection-foreground = #b4c9eb
";
        assert_eq!(render(&antarctic_night()), expected);
    }
}
