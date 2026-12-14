//! Writing files so that a reader never sees half of one.

use std::path::Path;

use anyhow::{Context, Result};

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
