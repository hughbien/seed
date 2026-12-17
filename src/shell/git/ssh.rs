use std::path::Path;

use crate::{copy::PreparedProject, scan};

use super::{Remote, checked, command, git, verify_empty};

const SSH_OPTIONS: [&str; 2] = ["-oBatchMode=yes", "-oStrictHostKeyChecking=yes"];

pub(super) fn create(
    root: &Path,
    work: &Path,
    host: &str,
    path: &str,
    project: PreparedProject<'_>,
    remote: &mut Remote,
) -> Result<(), String> {
    let url = format!("{host}:{path}");
    git(root, &["init", "--bare", "--template=", "bare"])?;
    if git(root, &["ls-remote", "--get-url", &url])? != format!("{url}\n").as_bytes() {
        return Err("Git configuration redirects the SSH repository URL".into());
    }

    let bare = root.join("bare");
    // Reuse the scan to reject links anywhere before asking scp to recurse.
    let inventory = scan::inventory(&bare, root)?;
    let files = inventory
        .iter()
        .filter(|entry| entry.path().components().count() == 1)
        .map(|entry| bare.join(entry.path()));

    // The validated path is relative to the SSH account's home. Only a successful,
    // exclusive mkdir authorizes an upload, including when the old directory is empty.
    *remote = Remote::Attempted(url.clone());
    checked(
        command(root, "ssh")
            .args(SSH_OPTIONS)
            .arg(host)
            .arg(format!("mkdir -m 700 '{path}'")),
        "SSH directory creation",
    )?;
    *remote = Remote::Created(url.clone());
    checked(
        command(root, "scp")
            .args(SSH_OPTIONS)
            .arg("-r")
            .args(files)
            .arg(format!("{url}/")),
        "scp upload",
    )?;

    git(
        root,
        &[
            "clone",
            "--no-checkout",
            "--template=",
            "--origin",
            "origin",
            "--",
            &url,
            "work",
        ],
    )?;
    verify_empty(work)?;
    if git(work, &["remote", "get-url", "origin"])? != format!("{url}\n").as_bytes() {
        return Err("cloned origin does not match the SSH profile".into());
    }
    ensure_empty_remote(work)?;
    project.write_into(work)?;
    ensure_empty_remote(work)
}

fn ensure_empty_remote(work: &Path) -> Result<(), String> {
    if !git(work, &["ls-remote", "origin"])?.is_empty() {
        return Err("SSH repository is not empty".into());
    }
    Ok(())
}
