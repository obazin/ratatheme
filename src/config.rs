//! Where the store and each target's files live, from
//! `~/.config/ratatheme/config.toml` when it exists, otherwise the defaults.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::Deserialize;

use crate::targets::Target;

/// The folders ratatheme reads and writes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Paths {
    /// One `<slug>.toml` per theme.
    pub store: PathBuf,
    /// Rex imports Ghostty theme files from here.
    pub rex_themes: PathBuf,
    pub ghostty_themes: PathBuf,
    /// The Neovim configuration: generated modules go under `lua/custom/`,
    /// `colors/` and `lua/lualine/themes/`.
    pub neovim_config: PathBuf,
    pub bat_themes: PathBuf,
}

/// The configuration: paths, and the targets `sync` writes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
    pub paths: Paths,
    pub targets: Vec<Target>,
}

/// The configuration file. Every key is optional; a path may start with `~/`.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct ConfigFile {
    store: Option<String>,
    rex: Option<String>,
    ghostty: Option<String>,
    neovim: Option<String>,
    bat: Option<String>,
    targets: Option<Vec<Target>>,
}

impl Config {
    pub fn defaults(home: &Path) -> Self {
        Self {
            paths: Paths {
                store: home.join("nix-config/themes"),
                rex_themes: home.join(".config/rex/themes"),
                ghostty_themes: home.join(".config/ghostty/themes"),
                neovim_config: home.join(".config/nvim"),
                bat_themes: home.join(".config/bat/themes"),
            },
            targets: Target::ALL.to_vec(),
        }
    }

    /// The default file is `~/.config/ratatheme/config.toml`; it may be absent.
    /// A file given explicitly must exist.
    pub fn load(home: &Path, file: Option<&Path>) -> Result<Self> {
        let default_file = home.join(".config/ratatheme/config.toml");
        let (path, text) = match file {
            Some(path) => (path, read(path)?),
            None => (default_file.as_path(), read_if_present(&default_file)?),
        };
        let file: ConfigFile =
            toml::from_str(&text).with_context(|| format!("reading {}", path.display()))?;
        Ok(Self::defaults(home).overridden_by(file, home))
    }

    /// The defaults with every setting `file` gives in their place.
    fn overridden_by(mut self, file: ConfigFile, home: &Path) -> Self {
        let paths = &mut self.paths;
        for (value, slot) in [
            (file.store, &mut paths.store),
            (file.rex, &mut paths.rex_themes),
            (file.ghostty, &mut paths.ghostty_themes),
            (file.neovim, &mut paths.neovim_config),
            (file.bat, &mut paths.bat_themes),
        ] {
            if let Some(value) = value {
                *slot = expand_home(&value, home);
            }
        }
        if let Some(targets) = file.targets {
            self.targets = targets;
        }
        self
    }
}

fn read(path: &Path) -> Result<String> {
    std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))
}

/// The file's text, or nothing when it does not exist.
fn read_if_present(path: &Path) -> Result<String> {
    match std::fs::read_to_string(path) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        other => other.with_context(|| format!("reading {}", path.display())),
    }
}

/// `value` as a path, a leading `~/` standing for `home`.
fn expand_home(value: &str, home: &Path) -> PathBuf {
    match value.strip_prefix("~/") {
        Some(rest) => home.join(rest),
        None => PathBuf::from(value),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_absent_default_file_gives_the_defaults() {
        let home = tempfile::tempdir().unwrap();
        let config = Config::load(home.path(), None).unwrap();
        assert_eq!(config, Config::defaults(home.path()));
        assert_eq!(config.paths.store, home.path().join("nix-config/themes"));
    }

    #[test]
    fn the_file_overrides_paths_and_targets() {
        let home = tempfile::tempdir().unwrap();
        let file = home.path().join("ratatheme.toml");
        std::fs::write(
            &file,
            "store = \"~/themes\"\nbat = \"/elsewhere/bat\"\ntargets = [\"neovim\", \"bat\"]\n",
        )
        .unwrap();
        let config = Config::load(home.path(), Some(&file)).unwrap();
        assert_eq!(config.paths.store, home.path().join("themes"));
        assert_eq!(config.paths.bat_themes, PathBuf::from("/elsewhere/bat"));
        assert_eq!(config.paths.neovim_config, home.path().join(".config/nvim"));
        assert_eq!(config.targets, [Target::Neovim, Target::Bat]);
    }

    #[test]
    fn a_missing_explicit_file_and_unknown_keys_are_errors() {
        let home = tempfile::tempdir().unwrap();
        assert!(Config::load(home.path(), Some(&home.path().join("absent.toml"))).is_err());
        let file = home.path().join("ratatheme.toml");
        std::fs::write(&file, "colour = \"blue\"\n").unwrap();
        assert!(Config::load(home.path(), Some(&file)).is_err());
    }
}
