mod common;

use std::fs;

use common::Sandbox;
use predicates::prelude::PredicateBooleanExt;
use predicates::str::contains;

#[test]
fn git_is_defined_and_null_without_the_flag_even_with_a_configured_default() {
    for config in [
        "git.default = 'home'\n[git.profiles.home]\ntype = 'local'",
        "bad TOML",
    ] {
        let sandbox = Sandbox::new();
        let source = sandbox.template("cli");
        fs::write(sandbox.home.path().join(".seed/config.toml"), config).unwrap();
        fs::write(source.join("git.j2"),
            r#"{% if git is defined and git is none %}off{% endif %}|{{ git or "" }}|{{ vars.git }}"#
        ).unwrap();
        sandbox
            .seed()
            .env("PATH", sandbox.home.path())
            .args(["hello", "-t", "cli", "-D", "git=private"])
            .assert()
            .success()
            .stdout("")
            .stderr("");
        assert_eq!(
            fs::read(sandbox.work.join("hello/git")).unwrap(),
            b"off||private"
        );
        assert!(!sandbox.work.join("hello/.git").exists());
    }
}

#[test]
fn renders_builtins_and_preserves_ordinary_files_and_sources() {
    let sandbox = Sandbox::new();
    let source = sandbox.template("cli");
    let manifest = "name = \"{{ project }}\"\n";
    fs::write(source.join("Cargo.toml.j2"), manifest).unwrap();
    fs::create_dir(source.join("docs")).unwrap();
    fs::write(source.join("docs/info.j2"), "{{ template }}: {{ project }}").unwrap();
    fs::write(source.join("literal"), b"{{ project }}\r\n\xff").unwrap();
    sandbox
        .seed()
        .args(["hello_world", "-t", "cli"])
        .assert()
        .success()
        .stdout("")
        .stderr("");

    let project = sandbox.work.join("hello_world");
    assert_eq!(
        fs::read(project.join("Cargo.toml")).unwrap(),
        b"name = \"hello_world\"\n"
    );
    assert_eq!(
        fs::read(project.join("docs/info")).unwrap(),
        b"cli: hello_world"
    );
    assert_eq!(
        fs::read(project.join("literal")).unwrap(),
        b"{{ project }}\r\n\xff"
    );
    assert!(!project.join("Cargo.toml.j2").exists());
    assert!(!project.join("docs/info.j2").exists());
    assert_eq!(
        fs::read_to_string(source.join("Cargo.toml.j2")).unwrap(),
        manifest
    );
    assert!(!source.join("Cargo.toml").exists());
}

#[test]
fn renders_a_readme_with_typed_data() {
    let sandbox = Sandbox::new();
    let source = sandbox.template("cli");
    let readme = r#"# {{ project }}
Generated from {{ template }} by {{ vars.author }}.
Features: {{ vars.features | join(", ") }}
Tests: {{ "enabled" if vars.tests else "disabled" }}
Database: {{ vars.database.host }}:{{ vars.database.port }}
"#;
    fs::write(source.join("README.md.j2"), readme).unwrap();
    fs::write(source.join("author.j2"), "{{ vars.author }}").unwrap();
    sandbox
        .seed()
        .args([
            "hello_world",
            "-t",
            "cli",
            "-D",
            "author=Hugh Bien",
            "--data",
            r#"features:=["async","logging"]"#,
            "-D",
            "tests:=false",
            "-D",
            r#"database:={"host":"localhost","port":5432}"#,
        ])
        .assert()
        .success()
        .stdout("")
        .stderr("");

    let project = sandbox.work.join("hello_world");
    assert_eq!(
        fs::read_to_string(project.join("README.md")).unwrap(),
        "# hello_world\nGenerated from cli by Hugh Bien.\nFeatures: async, logging\n\
         Tests: disabled\nDatabase: localhost:5432\n"
    );
    assert_eq!(fs::read(project.join("author")).unwrap(), b"Hugh Bien");
    assert!(!project.join("README.md.j2").exists());
    assert_eq!(
        fs::read_to_string(source.join("README.md.j2")).unwrap(),
        readme
    );
}

#[test]
fn a_bad_second_template_leaves_no_project() {
    for (invalid, reason) in [
        ("first line\n{{ missing }}", "undefined"),
        ("first line\n{{ vars.missing }}", "vars.missing"),
        ("first line\n{% invalid %}", "syntax error"),
    ] {
        let sandbox = Sandbox::new();
        let source = sandbox.template("cli");
        fs::write(source.join("a.j2"), "{{ project }}").unwrap();
        fs::write(source.join("b.j2"), invalid).unwrap();
        sandbox
            .seed()
            .args(["app", "-t", "cli", "-D", "token=unrelated-value"])
            .assert()
            .code(1)
            .stdout("")
            .stderr(contains("b.j2:2"))
            .stderr(contains(reason))
            .stderr(contains("unrelated-value").not());
        assert!(!sandbox.work.join("app").exists());
    }
}

#[test]
fn invalid_template_encoding_fails_before_writing() {
    let sandbox = Sandbox::new();
    fs::write(sandbox.template("cli").join("data.j2"), b"\xff").unwrap();
    sandbox
        .seed()
        .args(["app", "-t", "cli"])
        .assert()
        .code(1)
        .stdout("")
        .stderr(contains("data.j2"))
        .stderr(contains("UTF-8"));
    assert!(!sandbox.work.join("app").exists());
}

#[test]
fn reports_both_sources_of_a_collision_before_writing() {
    let sandbox = Sandbox::new();
    let source = sandbox.template("cli");
    fs::write(source.join("Cargo.toml"), "ordinary").unwrap();
    fs::write(source.join("Cargo.toml.j2"), "{{ project }}").unwrap();
    sandbox
        .seed()
        .args(["app", "-t", "cli"])
        .assert()
        .code(1)
        .stdout("")
        .stderr(contains("'Cargo.toml'"))
        .stderr(contains("'Cargo.toml.j2'"));
    assert!(!sandbox.work.join("app").exists());
}

#[cfg(unix)]
#[test]
fn preserves_rendered_script_permissions() {
    use std::os::unix::fs::PermissionsExt;

    let sandbox = Sandbox::new();
    let script = sandbox.template("cli").join("run.j2");
    fs::write(&script, "#!/bin/sh\necho {{ project }}\n").unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o700)).unwrap();
    sandbox.seed().args(["app", "-t", "cli"]).assert().success();
    let output = sandbox.work.join("app/run");
    assert_eq!(
        fs::metadata(&output).unwrap().permissions().mode() & 0o777,
        0o700
    );
    assert_eq!(fs::read(output).unwrap(), b"#!/bin/sh\necho app\n");
}
