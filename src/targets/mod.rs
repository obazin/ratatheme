//! The apps a theme is rendered for. Each target turns a theme into files,
//! then applies them: it tells the running app to pick the change up.
//!
//! Every program a target starts goes through [`Commands`], so tests can
//! record the calls instead of running them.

mod bat;
mod ghostty;
mod neovim;

use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};

use crate::config::Paths;
use crate::store::write_atomically;
use crate::theme::Theme;

pub use bat::render as render_bat_theme;
pub use neovim::neovim_sockets;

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

/// Runs programs on behalf of the targets.
pub trait Commands: Send + Sync {
    /// Runs `program` and returns its standard output, or an error carrying
    /// its standard error when it fails.
    fn run(&self, program: &str, arguments: &[String]) -> Result<String>;

    /// The sockets of the running Neovim instances.
    fn neovim_sockets(&self) -> Vec<PathBuf>;
}

/// [`Commands`] that start real processes.
pub struct SystemCommands;

impl Commands for SystemCommands {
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
        let mut directories: Vec<PathBuf> = ["TMPDIR", "XDG_RUNTIME_DIR"]
            .into_iter()
            .filter_map(std::env::var_os)
            .map(PathBuf::from)
            .collect();
        directories.push(std::env::temp_dir());
        // A Nix dev shell points TMPDIR at its own folder, while Neovim
        // started outside it listens in the per-user one macOS assigns.
        if cfg!(target_os = "macos")
            && let Ok(output) = self.run("getconf", &["DARWIN_USER_TEMP_DIR".to_owned()])
        {
            directories.push(PathBuf::from(output.trim()));
        }
        // `/var/folders/…/T/` and `/var/folders/…/T` are the same folder.
        for directory in &mut directories {
            *directory = directory.components().collect();
        }
        directories.sort();
        directories.dedup();
        let user = std::env::var("USER").unwrap_or_default();
        neovim_sockets(&directories, &user)
    }
}

/// What one target's sync did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TargetReport {
    pub target: Target,
    /// A short summary, or why it failed.
    pub outcome: Result<String, String>,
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

    pub fn render(self, theme: &Theme, paths: &Paths) -> Vec<GeneratedFile> {
        match self {
            Self::Rex => vec![GeneratedFile {
                path: paths.rex_themes.join(&theme.name),
                contents: ghostty::render(theme),
            }],
            Self::Ghostty => vec![GeneratedFile {
                path: paths.ghostty_themes.join(&theme.name),
                contents: ghostty::render(theme),
            }],
            Self::Neovim => neovim::render(theme, &paths.neovim_config),
            Self::Bat => vec![GeneratedFile {
                path: paths.bat_themes.join(format!("{}.tmTheme", theme.name)),
                contents: bat::render(theme),
            }],
        }
    }

    /// Tells the running app about the files [`Target::render`] wrote.
    /// `changed` says whether any of them changed.
    fn apply(
        self,
        theme: &Theme,
        paths: &Paths,
        changed: bool,
        commands: &dyn Commands,
    ) -> Result<String> {
        match self {
            Self::Rex => {
                if !changed {
                    return Ok("unchanged".to_owned());
                }
                let file = paths.rex_themes.join(&theme.name);
                commands.run("rex", &rex_import_arguments(&file))?;
                Ok("imported".to_owned())
            }
            Self::Ghostty => Ok(if changed {
                "written; reload Ghostty's config to see it".to_owned()
            } else {
                "unchanged".to_owned()
            }),
            Self::Neovim => neovim::apply(theme, commands),
            Self::Bat => {
                if !changed {
                    return Ok("unchanged".to_owned());
                }
                commands.run("bat", &["cache".to_owned(), "--build".to_owned()])?;
                Ok("cache rebuilt".to_owned())
            }
        }
    }

    /// Writes the target's files, then applies them.
    pub fn sync(self, theme: &Theme, paths: &Paths, commands: &dyn Commands) -> TargetReport {
        let outcome = (|| {
            let mut changed = false;
            for file in self.render(theme, paths) {
                changed |= write_atomically(&file.path, &file.contents)?;
            }
            self.apply(theme, paths, changed, commands)
        })();
        TargetReport {
            target: self,
            outcome: outcome.map_err(|error| format!("{error:#}")),
        }
    }
}

fn rex_import_arguments(file: &Path) -> Vec<String> {
    vec![
        "do".to_owned(),
        "client.theme.import".to_owned(),
        format!("path={}", file.display()),
    ]
}

/// Syncs `theme` to every target in `targets`, in order.
pub fn sync(
    theme: &Theme,
    paths: &Paths,
    targets: &[Target],
    commands: &dyn Commands,
) -> Vec<TargetReport> {
    targets
        .iter()
        .map(|target| target.sync(theme, paths, commands))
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
    pub(crate) struct RecordedCommands {
        pub(crate) calls: Mutex<Vec<String>>,
        pub(crate) sockets: Vec<PathBuf>,
        pub(crate) neovim_answer: String,
    }

    impl Commands for RecordedCommands {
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
        let commands = RecordedCommands::default();

        let reports = sync(&theme, &paths, &Target::ALL, &commands);
        let outcomes: Vec<_> = reports
            .iter()
            .map(|report| report.outcome.clone())
            .collect();
        assert_eq!(
            outcomes,
            [
                Ok("imported".to_owned()),
                Ok("written; reload Ghostty's config to see it".to_owned()),
                Ok("no running Neovim".to_owned()),
                Ok("cache rebuilt".to_owned()),
            ]
        );
        let rex_file = home.path().join(".config/rex/themes/Antarctic Night");
        assert_eq!(
            *commands.calls.lock().unwrap(),
            [
                format!("rex do client.theme.import path={}", rex_file.display()),
                "bat cache --build".to_owned()
            ]
        );
        assert!(
            home.path()
                .join(".config/ghostty/themes/Antarctic Night")
                .exists()
        );
        assert!(
            home.path()
                .join(".config/bat/themes/Antarctic Night.tmTheme")
                .exists()
        );
        assert!(
            home.path()
                .join(".config/nvim/lua/custom/antarctic-night.lua")
                .exists()
        );

        commands.calls.lock().unwrap().clear();
        let again = sync(&theme, &paths, &Target::ALL, &commands);
        assert!(
            again
                .iter()
                .filter(|report| report.target != Target::Neovim)
                .all(|report| report.outcome == Ok("unchanged".to_owned()))
        );
        assert!(commands.calls.lock().unwrap().is_empty());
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
            &RecordedCommands::default(),
        );
        assert!(reports[0].outcome.is_ok());
        assert!(
            reports[1].outcome.as_ref().unwrap_err().contains("blocker"),
            "{:?}",
            reports[1]
        );
    }
}
