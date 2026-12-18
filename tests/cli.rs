mod common;

use std::fs;

use common::Sandbox;
use predicates::prelude::PredicateBooleanExt;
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
            .stdout(contains("Scaffold new projects from templates"))
            .stdout(contains("Usage: seed"))
            .stdout(contains("<PROJECT>"))
            .stdout(contains("Name of the new project"))
            .stdout(contains("-t, --type <TYPE>"))
            .stdout(contains("-D, --data <KEY=VALUE|KEY:=JSON>"))
            .stdout(contains("-g, --git [<PROFILE>]"))
            .stdout(contains("Initialize a git repository"))
            .stdout(contains("-c, --config <PATH>"))
            .stdout(contains(
                "Use custom config file, defaults to ~/.seed/config.toml",
            ))
            .stdout(contains("-h, --help"))
            .stdout(contains("Print help\n"))
            .stdout(contains("Examples:").not())
            .stderr("");
    }
    assert!(!sandbox.home.path().join(".seed").exists());
    assert_eq!(sandbox.work.read_dir().unwrap().count(), 0);
}

#[test]
fn data_flags_each_accept_one_assignment_without_splitting_values() {
    let sandbox = Sandbox::new();
    fs::write(
        sandbox.template("cli").join("values.j2"),
        "{{ vars.a }}|{{ vars.b }}|{{ vars.c }}|{{ vars.d }}",
    )
    .unwrap();
    sandbox
        .seed()
        .args([
            "--data",
            "a=one,two",
            "app",
            "-t",
            "cli",
            "-D",
            "b=x=y",
            "-D",
            "c=",
            "--data",
            "d:=42",
        ])
        .assert()
        .success()
        .stdout("")
        .stderr("");
    assert_eq!(
        fs::read(sandbox.work.join("app/values")).unwrap(),
        b"one,two|x=y||42"
    );
}

#[test]
fn invalid_data_is_a_usage_error_before_template_lookup() {
    let sandbox = Sandbox::new();
    for (args, reason) in [
        (&["-D"][..], "--data"),
        (&["--data"], "--data"),
        (&["-D", "author"], "expected KEY=VALUE or KEY:=JSON"),
        (&["--data", "=hello"], "invalid key"),
        (&["--data", "db.host=x"], "invalid key 'db.host'"),
        (&["-D", "tests:="], "invalid JSON for 'tests'"),
        (&["-D", "db:={oops}"], "invalid JSON for 'db'"),
        (&["-D", "x=1", "--data", "x:=2"], "duplicate key 'x'"),
    ] {
        sandbox
            .seed()
            .args(["app", "-t", "absent"])
            .args(args)
            .assert()
            .code(2)
            .stdout("")
            .stderr(contains("error:"))
            .stderr(contains(reason));
    }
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

#[test]
fn invalid_git_options_are_usage_errors() {
    let sandbox = Sandbox::new();
    sandbox.template("cli");
    fs::write(
        sandbox.home.path().join(".seed/config.toml"),
        "[git.profiles.home]\ntype='local'",
    )
    .unwrap();
    for args in [
        &["hello", "--git="][..],
        &["hello", "--git", ""],
        &["hello", "--git", "--git", "home"],
        &["hello", "--config", "other.toml"],
        &["hello", "-c", "other.toml"],
        &["--git", "hello"],
    ] {
        sandbox
            .seed()
            .args(["-t", "cli"])
            .args(args)
            .assert()
            .code(2)
            .stdout("")
            .stderr(contains("error:"));
    }
    sandbox
        .seed()
        .args(["hello", "-t", "cli", "--git", "other"])
        .assert()
        .code(2)
        .stdout("")
        .stderr(contains("unknown --git profile 'other'"))
        .stderr(contains("home"));
    assert_eq!(sandbox.work.read_dir().unwrap().count(), 0);
}

#[test]
fn missing_or_invalid_git_configuration_fails_before_template_lookup() {
    let sandbox = Sandbox::new();
    let config = sandbox.home.path().join(".seed/config.toml");
    fs::create_dir(config.parent().unwrap()).unwrap();
    for (contents, reason) in [
        (None, "cannot read"),
        (Some("[git.profiles.home]\ntype='local'"), "git.default"),
        (Some("[git.profiles.home]\ntype='local'\nextra=1"), "extra"),
        (Some("[git"), "invalid TOML"),
    ] {
        if let Some(text) = contents {
            fs::write(&config, text).unwrap();
        }
        sandbox
            .seed()
            .args(["hello", "-t", "absent", "--git"])
            .assert()
            .code(1)
            .stdout("")
            .stderr(contains("config.toml"))
            .stderr(contains(reason));
    }
    assert_eq!(sandbox.work.read_dir().unwrap().count(), 0);
}
