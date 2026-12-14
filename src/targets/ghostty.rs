//! A Ghostty theme file, which Rex imports too.

use std::fmt::Write as _;

use super::{GeneratedFile, Outcome};
use crate::config::Paths;
use crate::theme::Theme;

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
    for (slot, colour) in terminal.ansi.iter().enumerate() {
        writeln!(text, "palette = {slot}={colour}").unwrap();
    }
    for (key, colour) in [
        ("background", terminal.background),
        ("foreground", terminal.foreground),
        ("cursor-color", terminal.cursor),
        ("cursor-text", terminal.cursor_text),
        ("selection-background", terminal.selection_background),
        ("selection-foreground", terminal.selection_foreground),
    ] {
        writeln!(text, "{key} = {colour}").unwrap();
    }
    text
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
