use std::fs;
use std::io;
use std::path::Path;

pub fn check_destination(path: &Path) -> Result<(), String> {
    match fs::symlink_metadata(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(format!(
            "cannot inspect destination '{}': {e}",
            path.display()
        )),
        Ok(_) => Err(format!("destination '{}' already exists", path.display())),
    }
}

/// Build beside the destination, then publish without replacing a concurrent creator.
pub fn publish(
    destination: &Path,
    build: impl FnOnce(&Path, &Path) -> Result<(), String>,
) -> Result<(), String> {
    let parent = destination
        .parent()
        .ok_or("missing project parent directory")?;
    let mut builder = tempfile::Builder::new();
    builder.prefix(".seed-");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        builder.permissions(fs::Permissions::from_mode(0o700));
    }
    let stage = builder
        .tempdir_in(parent)
        .map_err(|e| format!("cannot stage project in '{}': {e}", parent.display()))?;
    let root = stage.path();
    let work = root.join("work");
    let result = (|| {
        // Exercise the required rename operation on this filesystem before remote creation.
        let empty = root.join("empty");
        fs::create_dir(&empty)
            .and_then(|()| rename_new(&empty, &work))
            .map_err(|e| format!("cannot prepare Git working directory: {e}"))?;
        build(root, &work)?;
        rename_new(&work, destination).map_err(|e| match e.kind() {
            io::ErrorKind::AlreadyExists => {
                format!("destination '{}' already exists", destination.display())
            }
            _ => format!("cannot publish project '{}': {e}", destination.display()),
        })
    })();

    let path = root.to_owned();
    if let Err(e) = stage.close() {
        let cleanup = format!(
            "cannot clean up staging directory '{}': {e}",
            path.display()
        );
        if let Err(message) = result {
            return Err(format!("{message}\n{cleanup}"));
        }
        eprintln!("seed: warning: {cleanup}");
    }
    result
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
fn rename_new(from: &Path, to: &Path) -> io::Result<()> {
    use rustix::fs::{CWD, RenameFlags, renameat_with};

    renameat_with(CWD, from, CWD, to, RenameFlags::NOREPLACE)?;
    Ok(())
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
fn rename_new(_: &Path, _: &Path) -> io::Result<()> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "--git requires an exclusive directory rename on this platform",
    ))
}

#[cfg(all(test, any(target_os = "macos", target_os = "linux")))]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    #[test]
    fn publication_cannot_replace_a_directory_or_dangling_link_created_after_preflight() {
        for link in [true, false] {
            let root = tempfile::tempdir().unwrap();
            let dest = root.path().join("app");
            check_destination(&dest).unwrap();
            let result = publish(&dest, |_, work| {
                fs::write(work.join("generated"), "data").unwrap();
                if link {
                    symlink("missing", &dest).unwrap();
                } else {
                    fs::create_dir(&dest).unwrap();
                }
                Ok(())
            });
            assert!(result.is_err());
            if link {
                assert_eq!(fs::read_link(&dest).unwrap(), Path::new("missing"));
            } else {
                assert_eq!(dest.read_dir().unwrap().count(), 0);
            }
            assert_eq!(root.path().read_dir().unwrap().count(), 1);
        }
    }
}
