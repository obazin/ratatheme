//! Rex: it imports the Ghostty theme file, written to its own folder.

use std::path::{Path, PathBuf};

use anyhow::Result;

use super::{GeneratedFile, Outcome, System, ghostty};
use crate::config::Paths;
use crate::theme::Theme;

pub fn files(theme: &Theme, paths: &Paths) -> Vec<GeneratedFile> {
    vec![GeneratedFile {
        path: theme_file(theme, paths),
        contents: ghostty::render(theme),
    }]
}

/// Imports the theme file into the running Rex when it changed.
pub fn apply(theme: &Theme, paths: &Paths, changed: bool, system: &dyn System) -> Result<Outcome> {
    if !changed {
        return Ok(Outcome::Unchanged);
    }
    system.run("rex", &import_arguments(&theme_file(theme, paths)))?;
    Ok(Outcome::Applied("imported".to_owned()))
}

fn theme_file(theme: &Theme, paths: &Paths) -> PathBuf {
    paths.rex_themes.join(&theme.name)
}

fn import_arguments(file: &Path) -> Vec<String> {
    vec![
        "do".to_owned(),
        "client.theme.import".to_owned(),
        format!("path={}", file.display()),
    ]
}
