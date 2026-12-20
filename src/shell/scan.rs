use std::path::{Path, PathBuf};
use std::{fs, io};

use seed_core::{Entry, TemplateName};

/// Listing and completion offer the same immediate, non-symlink directories.
pub fn template_names(root: &Path) -> io::Result<Vec<String>> {
    let entries = match fs::read_dir(root) {
        Ok(entries) => entries,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e),
    };
    let mut names = Vec::new();
    for entry in entries {
        let entry = entry?;
        if !entry.file_type()?.is_dir() {
            continue;
        }
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        if !name.contains(char::is_control) && name.parse::<TemplateName>().is_ok() {
            names.push(name);
        }
    }
    names.sort();
    Ok(names)
}

pub fn inventory(source: &Path, cwd: &Path) -> Result<Vec<Entry>, String> {
    let metadata = fs::symlink_metadata(source)
        .map_err(|e| format!("cannot inspect template '{}': {e}", source.display()))?;
    if metadata.is_symlink() {
        return Err(unsupported(source, "symbolic link"));
    }
    if !metadata.is_dir() {
        return Err(format!(
            "template '{}' is not a directory",
            source.display()
        ));
    }
    if canonical(cwd)?.starts_with(canonical(source)?) {
        return Err(format!(
            "cannot create a project inside its own template '{}'",
            source.display()
        ));
    }

    let mut entries = Vec::new();
    let mut pending = vec![PathBuf::new()];
    while let Some(relative_dir) = pending.pop() {
        let dir = source.join(&relative_dir);
        let read_error = |e| format!("cannot read directory '{}': {e}", dir.display());
        for child in fs::read_dir(&dir).map_err(read_error)? {
            let child = child.map_err(read_error)?;
            let relative = relative_dir.join(child.file_name());
            let kind = child
                .file_type()
                .map_err(|e| format!("cannot inspect '{}': {e}", child.path().display()))?;
            if kind.is_dir() {
                pending.push(relative.clone());
                entries.push(Entry::Directory(relative));
            } else if kind.is_file() {
                entries.push(Entry::File(relative));
            } else if kind.is_symlink() {
                return Err(unsupported(&child.path(), "symbolic link"));
            } else {
                return Err(unsupported(&child.path(), "special file"));
            }
        }
    }
    Ok(entries)
}

fn canonical(path: &Path) -> Result<PathBuf, String> {
    fs::canonicalize(path).map_err(|e| format!("cannot resolve '{}': {e}", path.display()))
}

fn unsupported(path: &Path, kind: &str) -> String {
    format!("unsupported {kind} in template: '{}'", path.display())
}
