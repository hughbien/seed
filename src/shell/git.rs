mod github;
mod ssh;

use std::ffi::OsString;
use std::path::Path;
use std::process::{Command, Output, Stdio};
use std::{env, fs};

use seed_core::GitPlan;

use crate::{copy::PreparedProject, stage};

enum Remote {
    None,
    Attempted(String),
    Created(String),
}

pub fn create(
    plan: &GitPlan,
    project: PreparedProject<'_>,
    destination: &Path,
) -> Result<(), String> {
    let tools: &[&str] = match plan {
        GitPlan::Local => &["git"],
        GitPlan::Ssh { .. } => &["git", "ssh", "scp"],
        GitPlan::Github { .. } => &["git", "gh"],
    };
    for tool in tools {
        require_tool(tool)?;
    }

    let mut remote = Remote::None;
    let result = stage::publish(destination, |root, work| match plan {
        GitPlan::Local => {
            init(root, work)?;
            project.write_into(work)
        }
        GitPlan::Ssh { host, path } => ssh::create(root, work, host, path, project, &mut remote),
        GitPlan::Github {
            repository,
            visibility,
        } => {
            init(root, work)?;
            github::create(work, repository, *visibility, project, &mut remote)
        }
    });
    result.map_err(|message| match remote {
        Remote::None => message,
        Remote::Attempted(target) => format!(
            "{message}\nRemote '{target}' may already exist. Inspect it before retrying."
        ),
        Remote::Created(target) => format!(
            "{message}\nRemote '{target}' was created and left in place. Inspect it before retrying."
        ),
    })
}

// Resolve relative PATH entries before changing directory. A generated executable named
// "git" or "gh" must not become a setup command just because PATH contains ".".
fn tool_path() -> OsString {
    let path = env::var_os("PATH").unwrap_or_default();
    let cwd = env::current_dir().ok();
    let dirs = env::split_paths(&path).filter_map(|dir| {
        if dir.is_absolute() {
            Some(dir)
        } else {
            cwd.as_ref().map(|base| base.join(dir))
        }
    });
    env::join_paths(dirs).unwrap_or_default()
}

fn require_tool(tool: &str) -> Result<(), String> {
    let path = tool_path();
    if env::split_paths(&path).any(|dir| {
        let Ok(metadata) = dir.join(tool).metadata() else {
            return false;
        };
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            if metadata.permissions().mode() & 0o111 == 0 {
                return false;
            }
        }
        metadata.is_file()
    }) {
        Ok(())
    } else {
        Err(format!("--git requires '{tool}' on PATH"))
    }
}

fn command(dir: &Path, program: &str) -> Command {
    let mut cmd = Command::new(program);
    cmd.current_dir(dir)
        .env("PATH", tool_path())
        .stdin(Stdio::null())
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GH_PROMPT_DISABLED", "1")
        .env("GH_NO_UPDATE_NOTIFIER", "1")
        .env(
            "GIT_SSH_COMMAND",
            "ssh -oBatchMode=yes -oStrictHostKeyChecking=yes",
        )
        .env("GIT_SSH_VARIANT", "ssh")
        // Include Git commands started by gh without persisting settings in the repository.
        .env("GIT_CONFIG_COUNT", "1")
        .env("GIT_CONFIG_KEY_0", "core.hooksPath")
        .env("GIT_CONFIG_VALUE_0", "/dev/null");
    for key in [
        "GIT_DIR",
        "GIT_COMMON_DIR",
        "GIT_WORK_TREE",
        "GIT_INDEX_FILE",
        "GIT_OBJECT_DIRECTORY",
        "GIT_ALTERNATE_OBJECT_DIRECTORIES",
        "GIT_NAMESPACE",
        "GIT_CONFIG_PARAMETERS",
        "GIT_CONFIG",
        "GH_REPO",
        "GH_FORCE_TTY",
    ] {
        cmd.env_remove(key);
    }
    cmd
}

fn run(cmd: &mut Command, step: &str) -> Result<Output, String> {
    cmd.output().map_err(|e| format!("cannot run {step}: {e}"))
}

fn checked(cmd: &mut Command, step: &str) -> Result<Vec<u8>, String> {
    let output = run(cmd, step)?;
    if !output.status.success() {
        // Raw child diagnostics may contain credential-bearing URLs.
        return Err(format!("{step} failed ({})", output.status));
    }
    Ok(output.stdout)
}

fn git(dir: &Path, args: &[&str]) -> Result<Vec<u8>, String> {
    checked(command(dir, "git").args(args), &format!("git {}", args[0]))
}

fn init(root: &Path, work: &Path) -> Result<(), String> {
    git(root, &["init", "--template=", "work"])?;
    verify_empty(work)
}

fn verify_empty(work: &Path) -> Result<(), String> {
    let inspect = |e| format!("cannot inspect Git working directory: {e}");
    let mut metadata = false;
    for item in fs::read_dir(work).map_err(inspect)? {
        let entry = item.map_err(inspect)?;
        if entry.file_name() != ".git" || !entry.file_type().map_err(inspect)?.is_dir() {
            return Err("Git working directory is not empty".into());
        }
        metadata = true;
    }
    if !metadata {
        return Err("missing .git directory in new repository".into());
    }
    // A clone without a checkout can still have commits, branches, tags, or an index.
    if !git(work, &["for-each-ref", "--count=1"])?.is_empty()
        || !git(work, &["ls-files", "--stage"])?.is_empty()
    {
        return Err("new Git repository contains refs or staged files".into());
    }
    let head = run(
        command(work, "git").args(["rev-parse", "--verify", "--quiet", "HEAD"]),
        "git rev-parse",
    )?;
    match head.status.code() {
        Some(1) => Ok(()),
        Some(0) => Err("new Git repository already has a commit".into()),
        _ => Err("cannot verify HEAD in new Git repository".into()),
    }
}
