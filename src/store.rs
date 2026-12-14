//! The theme store: a folder with one `<slug>.toml` file per theme.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};

use crate::theme::Theme;

#[derive(Clone, Debug)]
pub struct Store {
    directory: PathBuf,
}

impl Store {
    pub fn new(directory: impl Into<PathBuf>) -> Self {
        Self {
            directory: directory.into(),
        }
    }

    pub fn directory(&self) -> &Path {
        &self.directory
    }

    pub fn path_of(&self, theme: &Theme) -> PathBuf {
        self.directory.join(format!("{}.toml", theme.slug()))
    }

    /// Every theme in the store, sorted by name. A file that does not parse is
    /// an error naming it, so a typo never silently drops a theme.
    pub fn load(&self) -> Result<Vec<Theme>> {
        let entries = std::fs::read_dir(&self.directory)
            .with_context(|| format!("reading the theme store {}", self.directory.display()))?;
        let mut themes = Vec::new();
        for entry in entries {
            let path = entry?.path();
            if path
                .extension()
                .is_some_and(|extension| extension == "toml")
            {
                let text = std::fs::read_to_string(&path)
                    .with_context(|| format!("reading {}", path.display()))?;
                let theme = Theme::from_toml(&text)
                    .with_context(|| format!("reading {}", path.display()))?;
                themes.push(theme);
            }
        }
        themes.sort_by_key(|theme| theme.name.to_lowercase());
        for pair in themes.windows(2) {
            if pair[0].slug() == pair[1].slug() {
                bail!(
                    "two themes in {} are named {}",
                    self.directory.display(),
                    pair[0].slug()
                );
            }
        }
        Ok(themes)
    }

    /// Writes `theme` to its file, replacing it whole so a reader never sees
    /// half a theme.
    pub fn save(&self, theme: &Theme) -> Result<PathBuf> {
        let path = self.path_of(theme);
        write_atomically(&path, &theme.to_toml())?;
        Ok(path)
    }
}

/// Writes `contents` to a sibling temporary file, then renames it over `path`,
/// creating the parent folders. Returns whether the contents changed.
pub fn write_atomically(path: &Path, contents: &str) -> Result<bool> {
    if std::fs::read_to_string(path).is_ok_and(|current| current == contents) {
        return Ok(false);
    }
    let parent = path
        .parent()
        .context("a file to write has a parent folder")?;
    std::fs::create_dir_all(parent).with_context(|| format!("creating {}", parent.display()))?;
    let file_name = path
        .file_name()
        .context("a file to write has a name")?
        .to_string_lossy();
    let temporary = parent.join(format!(".{file_name}.ratatheme-{}", std::process::id()));
    std::fs::write(&temporary, contents)
        .with_context(|| format!("writing {}", temporary.display()))?;
    // A link (home-manager's, into the Nix store) is replaced by the file
    // rather than written through.
    std::fs::rename(&temporary, path).with_context(|| format!("writing {}", path.display()))?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::tests::antarctic_night;

    #[test]
    fn saved_themes_load_back_sorted_by_name() {
        let directory = tempfile::tempdir().unwrap();
        let store = Store::new(directory.path());
        let antarctic = antarctic_night();
        let mut mocha = antarctic_night();
        mocha.name = "mocha-night".to_owned();
        assert_eq!(
            store.save(&mocha).unwrap(),
            directory.path().join("mocha-night.toml")
        );
        store.save(&antarctic).unwrap();
        std::fs::write(directory.path().join("notes.md"), "not a theme").unwrap();
        assert_eq!(store.load().unwrap(), [antarctic, mocha]);
    }

    #[test]
    fn a_broken_file_is_named() {
        let directory = tempfile::tempdir().unwrap();
        std::fs::write(directory.path().join("broken.toml"), "name = 3").unwrap();
        let error = format!("{:#}", Store::new(directory.path()).load().unwrap_err());
        assert!(error.contains("broken.toml"), "{error}");
    }

    #[test]
    fn writing_reports_whether_anything_changed_and_creates_folders() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("nested/folder/file.txt");
        assert!(write_atomically(&path, "one").unwrap());
        assert!(!write_atomically(&path, "one").unwrap());
        assert!(write_atomically(&path, "two").unwrap());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "two");
        assert_eq!(
            std::fs::read_dir(path.parent().unwrap()).unwrap().count(),
            1
        );
    }
}
