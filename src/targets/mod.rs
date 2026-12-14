//! The apps a theme is rendered for. Each target module turns a theme into
//! files, then applies them: it tells the running app to pick the change up.
//! This module only dispatches to them and writes their files.
//!
//! Everything a target reaches outside ratatheme's own files goes through
//! [`System`], so tests can record it instead.

mod bat;
mod ghostty;
mod neovim;
mod rex;

use std::fmt;
use std::path::PathBuf;
use std::process::Command;

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};

use crate::config::Paths;
use crate::files::write_atomically;
use crate::theme::Theme;

pub use bat::render as render_bat_theme;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Target {
    Rex,
    Ghostty,
    Neovim,
    Bat,
}

/// A file a target writes, whole.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GeneratedFile {
    pub path: PathBuf,
    pub contents: String,
}

/// The outside world the targets reach: the programs they run and the
/// running Neovim instances they reload.
pub trait System: Send + Sync {
    /// Runs `program` and returns its standard output, or an error carrying
    /// its standard error when it fails.
    fn run(&self, program: &str, arguments: &[String]) -> Result<String>;

    /// The sockets of the running Neovim instances.
    fn neovim_sockets(&self) -> Vec<PathBuf>;
}

/// The [`System`] ratatheme runs on: real processes and sockets.
pub struct HostSystem;

impl System for HostSystem {
    fn run(&self, program: &str, arguments: &[String]) -> Result<String> {
        let output = Command::new(program)
            .args(arguments)
            .output()
            .with_context(|| format!("starting {program}"))?;
        if !output.status.success() {
            let error = String::from_utf8_lossy(&output.stderr);
            bail!("{program} failed: {}", error.trim());
        }
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    }

    fn neovim_sockets(&self) -> Vec<PathBuf> {
        neovim::running_sockets(self)
    }
}

/// What applying a target's files did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The files were already up to date, so nothing was applied.
    Unchanged,
    /// A short summary of what applying them did.
    Applied(String),
}

/// What one target's sync did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TargetReport {
    pub target: Target,
    /// What it did, or why it failed.
    pub outcome: Result<Outcome, String>,
}

impl fmt::Display for TargetReport {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = self.target.label();
        match &self.outcome {
            Ok(Outcome::Unchanged) => write!(formatter, "{label}: unchanged"),
            Ok(Outcome::Applied(summary)) => write!(formatter, "{label}: {summary}"),
            Err(error) => write!(formatter, "{label} failed: {error}"),
        }
    }
}

impl Target {
    pub const ALL: [Self; 4] = [Self::Rex, Self::Ghostty, Self::Neovim, Self::Bat];

    pub fn label(self) -> &'static str {
        match self {
            Self::Rex => "Rex",
            Self::Ghostty => "Ghostty",
            Self::Neovim => "Neovim",
            Self::Bat => "bat",
        }
    }

    pub fn files(self, theme: &Theme, paths: &Paths) -> Vec<GeneratedFile> {
        match self {
            Self::Rex => rex::files(theme, paths),
            Self::Ghostty => ghostty::files(theme, paths),
            Self::Neovim => neovim::files(theme, paths),
            Self::Bat => bat::files(theme, paths),
        }
    }

    /// Tells the running app about the files [`Target::files`] wrote.
    /// `changed` says whether any of them changed.
    fn apply(
        self,
        theme: &Theme,
        paths: &Paths,
        changed: bool,
        system: &dyn System,
    ) -> Result<Outcome> {
        match self {
            Self::Rex => rex::apply(theme, paths, changed, system),
            Self::Ghostty => Ok(ghostty::apply(changed)),
            Self::Neovim => neovim::apply(theme, system),
            Self::Bat => bat::apply(changed, system),
        }
    }

    /// Writes the target's files, then applies them.
    pub fn sync(self, theme: &Theme, paths: &Paths, system: &dyn System) -> TargetReport {
        let outcome = self
            .write_files(theme, paths)
            .and_then(|changed| self.apply(theme, paths, changed, system));
        TargetReport {
            target: self,
            outcome: outcome.map_err(|error| format!("{error:#}")),
        }
    }

    /// Writes the target's files; true if any of them changed.
    fn write_files(self, theme: &Theme, paths: &Paths) -> Result<bool> {
        let mut changed = false;
        for file in self.files(theme, paths) {
            changed |= write_atomically(&file.path, &file.contents)?;
        }
        Ok(changed)
    }
}

/// Syncs `theme` to every target in `targets`, in order.
pub fn sync(
    theme: &Theme,
    paths: &Paths,
    targets: &[Target],
    system: &dyn System,
) -> Vec<TargetReport> {
    targets
        .iter()
        .map(|target| target.sync(theme, paths, system))
        .collect()
}

#[cfg(test)]
pub(crate) mod tests {
    use std::sync::Mutex;

    use super::*;
    use crate::config::Config;
    use crate::theme::tests::antarctic_night;

    /// Records every command and answers Neovim's with `neovim_answer`.
    #[derive(Default)]
    pub(crate) struct RecordedSystem {
        pub(crate) calls: Mutex<Vec<String>>,
        pub(crate) sockets: Vec<PathBuf>,
        pub(crate) neovim_answer: String,
    }

    impl System for RecordedSystem {
        fn run(&self, program: &str, arguments: &[String]) -> Result<String> {
            self.calls
                .lock()
                .unwrap()
                .push(format!("{program} {}", arguments.join(" ")));
            if program == "nvim" {
                if self.neovim_answer == "error" {
                    bail!("nvim failed: connection refused");
                }
                return Ok(self.neovim_answer.clone());
            }
            Ok(String::new())
        }

        fn neovim_sockets(&self) -> Vec<PathBuf> {
            self.sockets.clone()
        }
    }

    #[test]
    fn sync_writes_every_target_then_applies_only_what_changed() {
        let home = tempfile::tempdir().unwrap();
        let paths = Config::defaults(home.path()).paths;
        let theme = antarctic_night();
        let system = RecordedSystem::default();

        let reports = sync(&theme, &paths, &Target::ALL, &system);
        let summaries: Vec<String> = reports.iter().map(ToString::to_string).collect();
        assert_eq!(
            summaries,
            [
                "Rex: imported",
                "Ghostty: written; reload Ghostty's config to see it",
                "Neovim: no running Neovim",
                "bat: cache rebuilt",
            ]
        );
        let rex_file = home.path().join(".config/rex/themes/Antarctic Night");
        assert_eq!(
            *system.calls.lock().unwrap(),
            [
                format!("rex do client.theme.import path={}", rex_file.display()),
                "bat cache --build".to_owned()
            ]
        );
        for written in [
            ".config/ghostty/themes/Antarctic Night",
            ".config/bat/themes/Antarctic Night.tmTheme",
            ".config/nvim/lua/custom/antarctic-night.lua",
        ] {
            assert!(home.path().join(written).exists(), "{written}");
        }

        system.calls.lock().unwrap().clear();
        let again = sync(&theme, &paths, &Target::ALL, &system);
        assert!(
            again
                .iter()
                .filter(|report| report.target != Target::Neovim)
                .all(|report| report.outcome == Ok(Outcome::Unchanged))
        );
        assert!(system.calls.lock().unwrap().is_empty());
    }

    #[test]
    fn a_failing_write_is_reported_for_its_target_only() {
        let home = tempfile::tempdir().unwrap();
        let mut paths = Config::defaults(home.path()).paths;
        let blocker = home.path().join("blocker");
        std::fs::write(&blocker, "a file where a folder should be").unwrap();
        paths.bat_themes = blocker.join("themes");
        let reports = sync(
            &antarctic_night(),
            &paths,
            &[Target::Ghostty, Target::Bat],
            &RecordedSystem::default(),
        );
        assert!(reports[0].outcome.is_ok());
        let failure = reports[1].to_string();
        assert!(
            failure.starts_with("bat failed:") && failure.contains("blocker"),
            "{failure}"
        );
    }
}
