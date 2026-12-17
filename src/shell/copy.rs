use std::fs::{self, File, OpenOptions};
use std::io;
use std::path::Path;

use seed_core::{Entry, ProjectPlan};

pub fn execute(plan: &ProjectPlan, templates: &Path, cwd: &Path) -> Result<(), String> {
    let source = templates.join(plan.template_name().as_str());
    let destination = cwd.join(plan.project_name().as_str());
    fs::create_dir(&destination).map_err(|e| match e.kind() {
        io::ErrorKind::AlreadyExists => {
            format!("destination '{}' already exists", destination.display())
        }
        _ => format!("cannot create project '{}': {e}", destination.display()),
    })?;

    for entry in plan.entries() {
        let target = destination.join(entry.path());
        let result = match entry {
            Entry::Directory(_) => fs::create_dir(&target)
                .map_err(|e| format!("cannot create directory '{}': {e}", target.display())),
            Entry::File(path) => {
                let input = source.join(path);
                copy_file(&input, &target).map_err(|e| {
                    format!(
                        "cannot copy '{}' to '{}': {e}",
                        input.display(),
                        target.display()
                    )
                })
            }
        };
        if let Err(message) = result {
            return Err(format!(
                "{message}\nProject '{}' may be incomplete.",
                destination.display()
            ));
        }
    }
    Ok(())
}

fn copy_file(source: &Path, target: &Path) -> io::Result<()> {
    let mut input = File::open(source)?;
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};

        // Request ordinary permission bits at creation so the user's umask still applies.
        options.mode(input.metadata()?.permissions().mode() & 0o777);
    }
    let mut output = options.open(target)?;
    io::copy(&mut input, &mut output)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scan;
    use tempfile::tempdir;

    #[test]
    fn source_disappearing_after_planning_leaves_an_incomplete_project() {
        let root = tempdir().unwrap();
        let source = root.path().join("cli");
        fs::create_dir(&source).unwrap();
        fs::write(source.join("first"), "keep me").unwrap();
        fs::write(source.join("second"), "missing").unwrap();
        let entries = scan::inventory(&source, root.path()).unwrap();
        let plan =
            ProjectPlan::try_new("cli".parse().unwrap(), "app".parse().unwrap(), entries).unwrap();
        fs::remove_file(source.join("second")).unwrap();

        let error = execute(&plan, root.path(), root.path()).unwrap_err();
        assert!(error.contains("second"));
        assert!(error.contains("may be incomplete"));
        assert_eq!(fs::read(root.path().join("app/first")).unwrap(), b"keep me");
        assert!(
            execute(&plan, root.path(), root.path())
                .unwrap_err()
                .contains("already exists")
        );
    }
}
