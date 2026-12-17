use std::collections::HashMap;
use std::ffi::OsStr;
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

/// One operation relative to the template and project roots.
#[derive(Debug, PartialEq, Eq)]
pub enum Action {
    CreateDirectory(PathBuf),
    CopyFile(PathBuf),
    RenderFile {
        source: PathBuf,
        destination: PathBuf,
    },
}

impl Action {
    fn for_entry(entry: &Entry) -> Result<Self, PlanError> {
        let path = match entry {
            Entry::Directory(path) => return Ok(Self::CreateDirectory(path.clone())),
            Entry::File(path) => path,
        };

        // A bare ".j2" is a dotfile with no extension and would yield an empty name.
        if path.file_name() == Some(OsStr::new(".j2")) {
            return Err(PlanError::InvalidOutput(path.clone()));
        }
        if path.extension() != Some(OsStr::new("j2")) {
            return Ok(Self::CopyFile(path.clone()));
        }

        let stem = path
            .file_stem()
            .ok_or_else(|| PlanError::InvalidOutput(path.clone()))?;
        if !valid_relative_path(Path::new(stem)) {
            return Err(PlanError::InvalidOutput(path.clone()));
        }
        let destination = path.with_file_name(stem);
        if !valid_relative_path(&destination) {
            return Err(PlanError::InvalidOutput(path.clone()));
        }
        Ok(Self::RenderFile {
            source: path.clone(),
            destination,
        })
    }

    pub fn destination(&self) -> &Path {
        match self {
            Self::CreateDirectory(path) | Self::CopyFile(path) => path,
            Self::RenderFile { destination, .. } => destination,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum PlanError {
    InvalidPath(PathBuf),
    DuplicatePath(PathBuf),
    MissingParent(PathBuf),
    ParentIsFile(PathBuf),
    InvalidOutput(PathBuf),
    GitMetadata(PathBuf),
    OutputConflict { first: PathBuf, second: PathBuf },
}

impl fmt::Display for PlanError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (path, reason) = match self {
            Self::InvalidPath(path) => (path, "invalid relative path"),
            Self::DuplicatePath(path) => (path, "duplicate entry"),
            Self::MissingParent(path) => (path, "missing parent directory"),
            Self::ParentIsFile(path) => (path, "parent is a file"),
            Self::InvalidOutput(path) => (path, "invalid filename after stripping .j2"),
            Self::GitMetadata(path) => (path, "reserved .git path in Git project"),
            Self::OutputConflict { first, second } => {
                return write!(
                    f,
                    "template entries '{}' and '{}' have the same destination",
                    first.display(),
                    second.display()
                );
            }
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
    actions: Vec<Action>,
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
        let actions = entries
            .iter()
            .map(Action::for_entry)
            .collect::<Result<Vec<_>, _>>()?;
        let mut outputs = HashMap::new();
        for (entry, action) in entries.iter().zip(&actions) {
            if let Some(first) = outputs.insert(action.destination(), entry.path()) {
                return Err(PlanError::OutputConflict {
                    first: first.to_owned(),
                    second: entry.path().to_owned(),
                });
            }
        }
        Ok(Self {
            template_name,
            project_name,
            entries,
            actions,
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

    /// Validated output actions, ordered so directories precede their contents.
    pub fn actions(&self) -> &[Action] {
        &self.actions
    }

    /// Check final names, including those produced by stripping a template suffix.
    pub fn validate_for_git(&self) -> Result<(), PlanError> {
        if self.project_name.as_str().eq_ignore_ascii_case(".git") {
            return Err(PlanError::GitMetadata(self.project_name.as_str().into()));
        }
        for action in &self.actions {
            let path = action.destination();
            if path.iter().any(|name| name.eq_ignore_ascii_case(".git")) {
                return Err(PlanError::GitMetadata(path.to_owned()));
            }
        }
        Ok(())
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
    fn only_regular_files_with_a_final_lowercase_j2_suffix_are_rendered() {
        let plan = plan(vec![
            File("docs.j2/README.j2.j2".into()),
            File("plain.J2".into()),
            Directory("docs.j2".into()),
            File(".gitignore.j2".into()),
        ])
        .unwrap();
        assert_eq!(
            plan.actions(),
            [
                Action::RenderFile {
                    source: ".gitignore.j2".into(),
                    destination: ".gitignore".into(),
                },
                Action::CreateDirectory("docs.j2".into()),
                Action::CopyFile("plain.J2".into()),
                Action::RenderFile {
                    source: "docs.j2/README.j2.j2".into(),
                    destination: "docs.j2/README.j2".into(),
                },
            ]
        );
    }

    #[test]
    fn rejects_empty_and_traversing_rendered_names() {
        for path in [".j2", "..j2", "...j2", "src/...j2"] {
            assert_eq!(
                plan(vec![Directory("src".into()), File(path.into())]).unwrap_err(),
                PlanError::InvalidOutput(path.into())
            );
        }
    }

    #[test]
    fn git_projects_reserve_metadata_after_stripping_suffixes() {
        let project =
            ProjectPlan::try_new("cli".parse().unwrap(), ".Git".parse().unwrap(), vec![]).unwrap();
        assert!(matches!(
            project.validate_for_git(),
            Err(PlanError::GitMetadata(_))
        ));
        for path in [".git", ".git.j2", "src/.Git", "src/.GIT.j2"] {
            let tree = plan(vec![Directory("src".into()), File(path.into())]).unwrap();
            assert!(matches!(
                tree.validate_for_git(),
                Err(PlanError::GitMetadata(_))
            ));
        }
        plan(vec![File(".gitignore.j2".into())])
            .unwrap()
            .validate_for_git()
            .unwrap();
    }

    #[test]
    fn rendered_files_cannot_replace_files_or_directories() {
        for other in [File("output".into()), Directory("output".into())] {
            assert_eq!(
                plan(vec![File("output.j2".into()), other]).unwrap_err(),
                PlanError::OutputConflict {
                    first: "output".into(),
                    second: "output.j2".into(),
                }
            );
        }
    }

    #[cfg(unix)]
    #[test]
    fn strips_the_suffix_without_decoding_the_filename() {
        use std::ffi::OsStr;
        use std::os::unix::ffi::OsStrExt;

        let name = OsStr::from_bytes(b"data-\xff.j2");
        let plan = plan(vec![File(name.into())]).unwrap();
        assert_eq!(
            plan.actions()[0].destination().as_os_str().as_bytes(),
            b"data-\xff"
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
