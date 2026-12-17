mod common;

use common::Sandbox;
use predicates::str::contains;

#[test]
fn project_and_template_are_required() {
    let sandbox = Sandbox::new();
    for args in [
        &[][..],
        &["hello"],
        &["--type", "cli"],
        &["hello", "--type"],
        &["hello", "-t"],
    ] {
        sandbox
            .seed()
            .args(args)
            .assert()
            .code(2)
            .stdout("")
            .stderr(contains("error:"));
    }
    assert_eq!(sandbox.work.read_dir().unwrap().count(), 0);
}

#[test]
fn rejects_paths_in_either_name_before_writing() {
    let sandbox = Sandbox::new();
    sandbox.template("cli");
    for args in [
        ["../escape", "--type", "cli"],
        ["sub/app", "--type", "cli"],
        ["app", "--type", "../work"],
        ["app", "--type", r"C:\cli"],
    ] {
        sandbox
            .seed()
            .args(args)
            .assert()
            .code(2)
            .stdout("")
            .stderr(contains("single directory name"));
    }
    assert!(!sandbox.home.path().join("escape").exists());
    assert_eq!(sandbox.work.read_dir().unwrap().count(), 0);
}

#[test]
fn help_shows_usage_and_options() {
    let sandbox = Sandbox::new();
    for flag in ["-h", "--help"] {
        sandbox
            .seed()
            .arg(flag)
            .assert()
            .success()
            .stdout(contains("Usage: seed"))
            .stdout(contains("<PROJECT>"))
            .stdout(contains("-t, --type <TYPE>"))
            .stdout(contains("seed hello_world --type cli"))
            .stdout(contains("--help"))
            .stderr("");
    }
    assert!(!sandbox.home.path().join(".seed").exists());
    assert_eq!(sandbox.work.read_dir().unwrap().count(), 0);
}

#[test]
fn version_matches_the_package() {
    let sandbox = Sandbox::new();
    for flag in ["-V", "--version"] {
        sandbox
            .seed()
            .arg(flag)
            .assert()
            .success()
            .stdout(concat!("seed ", env!("CARGO_PKG_VERSION"), "\n"))
            .stderr("");
    }
    assert!(!sandbox.home.path().join(".seed").exists());
    assert_eq!(sandbox.work.read_dir().unwrap().count(), 0);
}

#[test]
fn unknown_flag_reports_an_error_on_stderr() {
    let sandbox = Sandbox::new();
    sandbox
        .seed()
        .arg("--unknown")
        .assert()
        .code(2)
        .stdout("")
        .stderr(contains("--unknown"));
    assert_eq!(sandbox.work.read_dir().unwrap().count(), 0);
}
