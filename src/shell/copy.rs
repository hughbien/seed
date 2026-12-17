use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::Path;

use seed_core::{Action, ProjectPlan, TemplateContext, TemplateVars};

enum Prepared {
    Directory,
    Copy,
    Rendered {
        text: String,
        permissions: fs::Permissions,
    },
}

pub struct PreparedProject<'a> {
    source: &'a Path,
    entries: Vec<(&'a Path, Prepared)>,
}

pub fn prepare<'a>(
    plan: &'a ProjectPlan,
    vars: &TemplateVars,
    source: &'a Path,
    profile: Option<&str>,
) -> Result<PreparedProject<'a>, String> {
    let context = TemplateContext::with_git(plan, vars, profile).map_err(|e| e.to_string())?;

    // Finish all rendering before creating anything in the project directory.
    let mut entries = Vec::with_capacity(plan.actions().len());
    for action in plan.actions() {
        let content = match action {
            Action::CreateDirectory(_) => Prepared::Directory,
            Action::CopyFile(_) => Prepared::Copy,
            Action::RenderFile { source: path, .. } => prepare_template(&context, source, path)?,
        };
        entries.push((action.destination(), content));
    }
    Ok(PreparedProject { source, entries })
}

impl PreparedProject<'_> {
    pub fn create(self, destination: &Path) -> Result<(), String> {
        fs::create_dir(destination).map_err(|e| match e.kind() {
            io::ErrorKind::AlreadyExists => {
                format!("destination '{}' already exists", destination.display())
            }
            _ => format!("cannot create project '{}': {e}", destination.display()),
        })?;
        self.write_into(destination).map_err(|message| {
            format!(
                "{message}\nProject '{}' may be incomplete.",
                destination.display()
            )
        })
    }

    /// Fill a newly created directory or a verified empty Git working tree.
    pub fn write_into(self, destination: &Path) -> Result<(), String> {
        for (path, content) in self.entries {
            let target = destination.join(path);
            match content {
                Prepared::Directory => fs::create_dir(&target)
                    .map_err(|e| format!("cannot create directory '{}': {e}", target.display())),
                Prepared::Copy => {
                    let input = self.source.join(path);
                    copy_file(&input, &target).map_err(|e| {
                        format!(
                            "cannot copy '{}' to '{}': {e}",
                            input.display(),
                            target.display()
                        )
                    })
                }
                Prepared::Rendered { text, permissions } => create_file(&target, permissions)
                    .and_then(|mut output| output.write_all(text.as_bytes()))
                    .map_err(|e| format!("cannot write '{}': {e}", target.display())),
            }?;
        }
        Ok(())
    }
}

fn prepare_template(
    context: &TemplateContext,
    root: &Path,
    path: &Path,
) -> Result<Prepared, String> {
    let read_error = |e| format!("cannot read template '{}': {e}", path.display());
    let mut input = File::open(root.join(path)).map_err(read_error)?;
    let permissions = input.metadata().map_err(read_error)?.permissions();
    let mut source = String::new();
    input.read_to_string(&mut source).map_err(read_error)?;
    let text = context
        .render(path, &source)
        .map_err(|e| format!("cannot render template: {e}"))?;
    Ok(Prepared::Rendered { text, permissions })
}

fn copy_file(source: &Path, target: &Path) -> io::Result<()> {
    let mut input = File::open(source)?;
    let mut output = create_file(target, input.metadata()?.permissions())?;
    io::copy(&mut input, &mut output)?;
    Ok(())
}

fn create_file(target: &Path, _permissions: fs::Permissions) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};

        // Request ordinary permission bits at creation so the user's umask still applies.
        options.mode(_permissions.mode() & 0o777);
    }
    options.open(target)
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

        let vars = TemplateVars::default();
        let execute = || prepare(&plan, &vars, &source, None)?.create(&root.path().join("app"));
        let error = execute().unwrap_err();
        assert!(error.contains("second"));
        assert!(error.contains("may be incomplete"));
        assert_eq!(fs::read(root.path().join("app/first")).unwrap(), b"keep me");
        assert!(execute().unwrap_err().contains("already exists"));
    }
}
