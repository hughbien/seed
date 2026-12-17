use std::collections::HashMap;
use std::fmt;
use std::path::{Component, Path, PathBuf};

use crate::{ProjectName, TemplateName};

/// A template entry relative to the template root, including empty directories.
#[derive(Debug, PartialEq, Eq)]
pub enum Entry {
    Directory(PathBuf),
    File(PathBuf),
}

impl Entry {
    pub fn path(&self) -> &Path {
        match self {
            Self::Directory(path) | Self::File(path) => path,
        }
    }

    fn order_key(&self) -> (usize, &Path) {
        (self.path().components().count(), self.path())
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum PlanError {
    InvalidPath(PathBuf),
    DuplicatePath(PathBuf),
    MissingParent(PathBuf),
    ParentIsFile(PathBuf),
}

impl fmt::Display for PlanError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (path, reason) = match self {
            Self::InvalidPath(path) => (path, "invalid relative path"),
            Self::DuplicatePath(path) => (path, "duplicate entry"),
            Self::MissingParent(path) => (path, "missing parent directory"),
            Self::ParentIsFile(path) => (path, "parent is a file"),
        };
        write!(f, "invalid template entry '{}': {reason}", path.display())
    }
}

impl std::error::Error for PlanError {}

/// A validated template tree and the name of the project it will create.
#[derive(Debug)]
pub struct ProjectPlan {
    template_name: TemplateName,
    project_name: ProjectName,
    entries: Vec<Entry>,
}

impl ProjectPlan {
    /// Validate the tree and put parents before children, independent of scan order.
    /// The root is implicit. Every other parent must be an explicit directory.
    pub fn try_new(
        template_name: TemplateName,
        project_name: ProjectName,
        mut entries: Vec<Entry>,
    ) -> Result<Self, PlanError> {
        entries.sort_unstable_by(|a, b| a.order_key().cmp(&b.order_key()));
        let mut seen = HashMap::new();
        for entry in &entries {
            let path = entry.path();
            if !valid_relative_path(path) {
                return Err(PlanError::InvalidPath(path.to_owned()));
            }
            if seen.insert(path, entry).is_some() {
                return Err(PlanError::DuplicatePath(path.to_owned()));
            }
            if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
                match seen.get(parent) {
                    Some(Entry::Directory(_)) => {}
                    Some(Entry::File(_)) => return Err(PlanError::ParentIsFile(path.to_owned())),
                    None => return Err(PlanError::MissingParent(path.to_owned())),
                }
            }
        }
        Ok(Self {
            template_name,
            project_name,
            entries,
        })
    }

    pub fn template_name(&self) -> &TemplateName {
        &self.template_name
    }

    pub fn project_name(&self) -> &ProjectName {
        &self.project_name
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }
}

fn valid_relative_path(path: &Path) -> bool {
    !path.as_os_str().is_empty()
        && !path.as_os_str().as_encoded_bytes().contains(&0)
        && path
            .components()
            .all(|part| matches!(part, Component::Normal(_)))
}

#[cfg(test)]
mod tests {
    use super::Entry::{Directory, File};
    use super::*;

    fn plan(entries: Vec<Entry>) -> Result<ProjectPlan, PlanError> {
        ProjectPlan::try_new(
            "cli".parse().unwrap(),
            "hello_world".parse().unwrap(),
            entries,
        )
    }

    #[test]
    fn empty_plan_retains_both_names() {
        let plan = plan(vec![]).unwrap();
        assert_eq!(plan.template_name().as_str(), "cli");
        assert_eq!(plan.project_name().as_str(), "hello_world");
        assert!(plan.entries().is_empty());
    }

    #[cfg(unix)]
    #[test]
    fn preserves_non_utf8_entry_names() {
        use std::ffi::OsStr;
        use std::os::unix::ffi::OsStrExt;

        let name = OsStr::from_bytes(b"data-\xff");
        let plan = plan(vec![File(name.into())]).unwrap();
        assert_eq!(plan.entries()[0].path().as_os_str(), name);
    }

    #[test]
    fn orders_entries_by_depth_then_path() {
        let plan = plan(vec![
            File("src/main.rs".into()),
            Directory("src".into()),
            File("README.md".into()),
            Directory("src/bin".into()),
        ])
        .unwrap();
        assert_eq!(
            plan.entries(),
            [
                File("README.md".into()),
                Directory("src".into()),
                Directory("src/bin".into()),
                File("src/main.rs".into()),
            ]
        );
    }

    #[test]
    fn rejects_invalid_entry_paths() {
        for path in ["", ".", "..", "/root", "../escape", "src/../file", "a\0b"] {
            assert_eq!(
                plan(vec![File(path.into())]).unwrap_err(),
                PlanError::InvalidPath(path.into())
            );
        }
    }

    #[test]
    fn rejects_duplicate_and_conflicting_entries() {
        for other in [File("src".into()), Directory("src".into())] {
            assert_eq!(
                plan(vec![File("src".into()), other]).unwrap_err(),
                PlanError::DuplicatePath("src".into())
            );
        }
    }

    #[test]
    fn rejects_missing_parents_and_file_parents() {
        assert_eq!(
            plan(vec![File("src/main.rs".into())]).unwrap_err(),
            PlanError::MissingParent("src/main.rs".into())
        );
        assert_eq!(
            plan(vec![File("src".into()), File("src/main.rs".into())]).unwrap_err(),
            PlanError::ParentIsFile("src/main.rs".into())
        );
    }
}
