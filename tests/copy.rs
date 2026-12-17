mod common;

use std::fs;

use common::Sandbox;
use predicates::str::contains;

#[test]
fn copies_the_contents_verbatim_without_an_extra_directory_level() {
    let sandbox = Sandbox::new();
    let source = sandbox.template("cli");
    for dir in ["assets", "src", "empty"] {
        fs::create_dir(source.join(dir)).unwrap();
    }
    let files: &[(&str, &[u8])] = &[
        (".gitignore", b"target\n"),
        (
            "Cargo.toml.j2",
            b"name = \"{{ project_name }}\"\r\n{% invalid",
        ),
        ("assets/logo.png", b"\x89PNG\0\xff\xfe"),
        ("src/main.rs", b"fn main() {}\n"),
    ];
    for (path, bytes) in files {
        fs::write(source.join(path), bytes).unwrap();
    }

    sandbox
        .seed()
        .args(["hello_world", "--type", "cli"])
        .assert()
        .success()
        .stdout("")
        .stderr("");

    let project = sandbox.work.join("hello_world");
    for root in [&project, &source] {
        assert_eq!(root.read_dir().unwrap().count(), 5);
        assert_eq!(root.join("empty").read_dir().unwrap().count(), 0);
        assert_eq!(root.join("assets").read_dir().unwrap().count(), 1);
        assert_eq!(root.join("src").read_dir().unwrap().count(), 1);
        for (path, bytes) in files {
            assert_eq!(fs::read(root.join(path)).unwrap(), *bytes, "{path}");
        }
    }
    fs::write(project.join("src/main.rs"), "edited").unwrap();
    assert_eq!(
        fs::read(source.join("src/main.rs")).unwrap(),
        b"fn main() {}\n"
    );
}

#[test]
fn selects_an_empty_template_and_allows_spaces_and_unicode() {
    let sandbox = Sandbox::new();
    let other = sandbox.template("cli");
    fs::write(other.join("unrelated"), "").unwrap();
    sandbox.template("web app");
    sandbox
        .seed()
        .args(["café site", "--type", "web app"])
        .assert()
        .success()
        .stdout("")
        .stderr("");
    assert_eq!(
        sandbox.work.join("café site").read_dir().unwrap().count(),
        0
    );
}

#[test]
fn refuses_missing_templates_and_regular_files_before_writing() {
    let sandbox = Sandbox::new();
    let templates = sandbox.home.path().join(".seed");
    fs::create_dir(&templates).unwrap();
    fs::write(templates.join("file"), "data").unwrap();
    for template in ["missing", "file"] {
        sandbox
            .seed()
            .args(["app", "--type", template])
            .assert()
            .code(1)
            .stdout("")
            .stderr(contains(template));
    }
    assert!(!sandbox.work.join("app").exists());
}

#[test]
fn refuses_an_existing_file_or_empty_directory() {
    let sandbox = Sandbox::new();
    fs::write(sandbox.template("cli").join("new"), "new").unwrap();
    let file = sandbox.work.join("file");
    let empty = sandbox.work.join("empty");
    fs::write(&file, "original").unwrap();
    fs::create_dir(&empty).unwrap();
    for name in ["empty", "file"] {
        sandbox
            .seed()
            .args([name, "--type", "cli"])
            .assert()
            .code(1)
            .stdout("")
            .stderr(contains(name))
            .stderr(contains("already exists"));
    }
    assert_eq!(empty.read_dir().unwrap().count(), 0);
    assert_eq!(fs::read(&file).unwrap(), b"original");
}

#[test]
fn running_twice_preserves_local_edits() {
    let sandbox = Sandbox::new();
    fs::write(sandbox.template("cli").join("notes"), "original").unwrap();
    let args = ["app", "--type", "cli"];
    sandbox.seed().args(args).assert().success();
    let notes = sandbox.work.join("app/notes");
    fs::write(&notes, "edited").unwrap();
    sandbox
        .seed()
        .args(args)
        .assert()
        .code(1)
        .stdout("")
        .stderr(contains("already exists"));
    assert_eq!(fs::read(notes).unwrap(), b"edited");
}

#[test]
fn refuses_to_copy_a_template_into_itself() {
    let sandbox = Sandbox::new();
    let template = sandbox.template("cli");
    let nested = template.join("nested");
    fs::create_dir(&nested).unwrap();
    for dir in [&template, &nested] {
        sandbox
            .seed()
            .current_dir(dir)
            .args(["app", "--type", "cli"])
            .assert()
            .code(1)
            .stdout("")
            .stderr(contains("inside its own template"));
        assert!(!dir.join("app").exists());
    }
}

#[cfg(unix)]
mod unix {
    use super::*;
    use std::os::unix::fs::{PermissionsExt, symlink};
    use std::os::unix::net::UnixListener;

    #[test]
    fn refuses_linked_templates_and_nested_links_before_writing() {
        let sandbox = Sandbox::new();
        let source = sandbox.template("cli");
        let linked = sandbox.home.path().join(".seed/linked");
        symlink(&source, linked).unwrap();
        fs::write(source.join("regular"), "regular").unwrap();
        let nested = source.join("nested");
        fs::create_dir(&nested).unwrap();
        symlink("missing", nested.join("link")).unwrap();
        for (template, path) in [("linked", "linked"), ("cli", "link")] {
            sandbox
                .seed()
                .args(["app", "--type", template])
                .assert()
                .code(1)
                .stdout("")
                .stderr(contains("symbolic link"))
                .stderr(contains(path));
            assert!(!sandbox.work.join("app").exists());
        }
    }

    #[test]
    fn refuses_a_dangling_destination_symlink() {
        let sandbox = Sandbox::new();
        sandbox.template("cli");
        let link = sandbox.work.join("app");
        let target = sandbox.work.join("elsewhere");
        symlink(&target, &link).unwrap();
        sandbox
            .seed()
            .args(["app", "--type", "cli"])
            .assert()
            .code(1)
            .stdout("")
            .stderr(contains("already exists"));
        assert_eq!(link.read_link().unwrap(), target);
        assert!(!target.exists());
    }

    #[test]
    fn refuses_sockets_before_writing() {
        let sandbox = Sandbox::new();
        let socket = sandbox.template("cli").join("socket");
        let _listener = UnixListener::bind(socket).unwrap();
        sandbox
            .seed()
            .args(["app", "--type", "cli"])
            .assert()
            .code(1)
            .stdout("")
            .stderr(contains("special file"))
            .stderr(contains("socket"));
        assert!(!sandbox.work.join("app").exists());
    }

    #[test]
    fn preserves_executable_permissions() {
        let sandbox = Sandbox::new();
        let source = sandbox.template("cli");
        let script = source.join("run");
        fs::write(&script, b"#!/bin/sh\nexit 1\n").unwrap();
        fs::set_permissions(&script, fs::Permissions::from_mode(0o700)).unwrap();
        sandbox
            .seed()
            .args(["app", "--type", "cli"])
            .assert()
            .success();
        let copied = sandbox.work.join("app/run");
        assert_eq!(fs::read(&copied).unwrap(), fs::read(&script).unwrap());
        assert_eq!(
            fs::metadata(copied).unwrap().permissions().mode() & 0o777,
            0o700
        );
    }

    // macOS filesystems can reject non-UTF-8 filenames when creating the fixture.
    #[cfg(not(target_vendor = "apple"))]
    #[test]
    fn copies_non_utf8_filenames() {
        use std::ffi::OsStr;
        use std::os::unix::ffi::OsStrExt;

        let sandbox = Sandbox::new();
        let name = OsStr::from_bytes(b"data-\xff");
        fs::write(sandbox.template("cli").join(name), b"data").unwrap();
        sandbox
            .seed()
            .args(["app", "--type", "cli"])
            .assert()
            .success();
        assert_eq!(
            fs::read(sandbox.work.join("app").join(name)).unwrap(),
            b"data"
        );
    }
}
