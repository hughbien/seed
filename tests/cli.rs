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
            .stdout(contains("Usage: seed <PROJECT> --type <TYPE> [OPTIONS]\n"))
            .stdout(contains("seed --list [<TYPE>]"))
            .stdout(contains("seed --list --git"))
            .stdout(contains("Name of the new project"))
            .stdout(contains("-t, --type <TYPE>"))
            .stdout(contains("-D, --data <KEY=VALUE|KEY:=JSON>"))
            .stdout(contains("-g, --git [<PROFILE>]"))
            .stdout(contains("Initialize a git repository"))
            .stdout(contains("-l, --list"))
            .stdout(contains(
                "List project types, show variables for <TYPE>, or list Git profiles (-g)",
            ))
            .stdout(contains("--config").not())
            .stdout(contains("-c,").not())
            .stdout(contains("-h, --help"))
            .stdout(contains("Print help\n"))
            .stdout(contains("Examples:").not())
            .stderr("");
    }
    assert!(!sandbox.home.path().join(".seed").exists());
    assert_eq!(sandbox.work.read_dir().unwrap().count(), 0);
}

#[test]
fn lists_only_installed_types_with_optional_descriptions() {
    let sandbox = Sandbox::new();
    sandbox.template("web/nested");
    sandbox.template("misc");
    sandbox.template("cli");
    let root = sandbox.home.path().join(".seed");
    #[cfg(unix)]
    std::os::unix::fs::symlink(root.join("cli"), root.join("linked")).unwrap();
    fs::write(
        root.join("config.toml"),
        r#"
            [types.web]
            description = "Static site"
            [types.cli]
            description = "Rust CLI"
            [types.cli.vars]
            name = "Name to greet"
            [types.other]
            description = "Missing directory"
            [git]
            default = "unknown"
        "#,
    )
    .unwrap();
    for flag in ["-l", "--list"] {
        sandbox
            .seed()
            .arg(flag)
            .assert()
            .success()
            .stderr("")
            .stdout(concat!(
                "Project types\n\n",
                "  cli    Rust CLI\n",
                "  misc\n",
                "  web    Static site\n\n",
                "Run seed -l <TYPE> to see available variables.\n"
            ));
        assert_completion(&sandbox, &[flag, ""], "cli\nmisc\nweb");
        assert_completion(&sandbox, &[flag, "cl"], "cli");
        sandbox
            .seed()
            .args([flag, "web"])
            .assert()
            .success()
            .stderr("")
            .stdout("web\n\n  Static site\n\nUsage\n\n  seed <PROJECT> -t web [-D KEY=VALUE]...\n");
    }
    sandbox
        .seed()
        .args(["-l", "other"])
        .assert()
        .code(1)
        .stdout("")
        .stderr(contains("unknown project type 'other'"))
        .stderr(contains("seed -l"));
    assert_eq!(sandbox.work.read_dir().unwrap().count(), 0);
}

#[test]
fn lists_documented_variables_without_reading_template_contents() {
    let sandbox = Sandbox::new();
    fs::write(sandbox.template("web app").join("broken.j2"), "{% invalid").unwrap();
    fs::write(
        sandbox.home.path().join(".seed/config.toml"),
        r#"
        [types."web app"]
        description = "Static site"
        [types."web app".vars]
        title = "Website title"
        author = "Author name"
    "#,
    )
    .unwrap();
    for flag in ["-l", "--list"] {
        sandbox
            .seed()
            .args([flag, "web app"])
            .assert()
            .success()
            .stderr("")
            .stdout(concat!(
                "web app\n\n  Static site\n\n",
                "Variables\n\n  author    Author name\n  title     Website title\n\n",
                "Usage\n\n  seed <PROJECT> -t 'web app' [-D KEY=VALUE]...\n\n",
                "  Use KEY=VALUE for strings and KEY:=JSON for JSON values.\n"
            ));
    }
    sandbox
        .seed()
        .arg("-lg")
        .assert()
        .success()
        .stderr("")
        .stdout(contains("No Git profiles configured"));
    assert_eq!(sandbox.work.read_dir().unwrap().count(), 0);
}

#[test]
fn listing_works_without_a_config_and_leaves_the_home_untouched() {
    let sandbox = Sandbox::new();
    sandbox
        .seed()
        .arg("-l")
        .assert()
        .success()
        .stderr("")
        .stdout(contains("No project types"));
    sandbox
        .seed()
        .arg("-lg")
        .assert()
        .success()
        .stderr("")
        .stdout(contains("No Git profiles"));
    assert!(!sandbox.home.path().join(".seed").exists());
    sandbox.template("cli");
    sandbox
        .seed()
        .arg("-l")
        .assert()
        .success()
        .stderr("")
        .stdout(contains("  cli\n"));
    sandbox
        .seed()
        .args(["--list", "cli"])
        .assert()
        .success()
        .stderr("")
        .stdout("cli\n\nUsage\n\n  seed <PROJECT> -t cli [-D KEY=VALUE]...\n");
    assert!(!sandbox.home.path().join(".seed/config.toml").exists());
    assert_eq!(sandbox.work.read_dir().unwrap().count(), 0);
}

#[test]
fn listing_keeps_a_leading_dash_in_the_template_name() {
    let sandbox = Sandbox::new();
    sandbox.template("-cli");
    sandbox
        .seed()
        .args(["-l", "--", "-cli"])
        .assert()
        .success()
        .stderr("")
        .stdout(contains("seed <PROJECT> --type=-cli"));
}

#[test]
fn lists_profile_summaries_without_git_or_remote_details() {
    let sandbox = Sandbox::new();
    let root = sandbox.home.path().join(".seed");
    fs::create_dir(&root).unwrap();
    fs::write(
        root.join("config.toml"),
        r#"
        [types.cli]
        description = "Rust CLI"
        [git]
        default = "ssh"
        [git.profiles.ssh]
        type = "ssh"
        description = "Personal projects"
        url = "me@private.example:git/{{ project }}"
        [git.profiles.local]
        type = "local"
        [git.profiles.github]
        type = "github"
        owner = "private-org"
    "#,
    )
    .unwrap();
    for args in [&["-lg"][..], &["--list", "--git"], &["-l", "-g"]] {
        sandbox
            .seed()
            .env("PATH", &sandbox.work)
            .args(args)
            .assert()
            .success()
            .stderr("")
            .stdout(concat!(
                "Git profiles\n\n",
                "  github    GitHub, private\n",
                "  local     Local repository\n",
                "  ssh       Personal projects (default)\n\n",
                "Usage\n\n  seed <PROJECT> -t <TYPE> --git [PROFILE]\n"
            ));
    }
    assert_completion(&sandbox, &["-lg", ""], "");
    assert_completion(&sandbox, &["-lg"], "");
    assert_completion(&sandbox, &["--list", "--git", ""], "");
    assert_completion(&sandbox, &["hello", "-g", ""], "github\nlocal\nssh");
    assert_eq!(sandbox.work.read_dir().unwrap().count(), 0);
}

#[test]
fn listing_rejects_conflicting_or_invalid_arguments_before_lookup() {
    let sandbox = Sandbox::new();
    for args in [
        &["-l", "-t", "cli"][..],
        &["-lt", "cli"],
        &["--list", "--type=cli"],
        &["-lg", "local"],
        &["--list", "--git=local"],
        &["-l", "cli", "--git"],
        &["--list", "../bad"],
        &["-l", "-D", "name=World"],
        &["-l", "cli", "web"],
    ] {
        sandbox
            .seed()
            .args(args)
            .assert()
            .code(2)
            .stdout("")
            .stderr(contains("error:"));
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
fn rejects_config_flags_even_with_git() {
    let sandbox = Sandbox::new();
    for flag in ["-c", "--config"] {
        sandbox
            .seed()
            .args(["hello", "-t", "cli", "--git", "local", flag, "other.toml"])
            .assert()
            .code(2)
            .stdout("")
            .stderr(contains(format!("unexpected argument '{flag}'")));
    }
    assert_completion(&sandbox, &["hello", "--con"], "");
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

fn assert_completion(sandbox: &Sandbox, args: &[&str], expected: &str) {
    sandbox
        .seed()
        .env("SEED_COMPLETE", "bash")
        .env("_CLAP_COMPLETE_INDEX", args.len().to_string())
        .env("_CLAP_IFS", "\n")
        .args(["--", "seed"])
        .args(args)
        .assert()
        .success()
        .stdout(expected.to_owned())
        .stderr("");
}

#[test]
fn completes_only_valid_immediate_template_directories() {
    let sandbox = Sandbox::new();
    assert_completion(&sandbox, &["app", "--type", ""], "");
    assert!(!sandbox.home.path().join(".seed").exists());

    sandbox.template("web app");
    sandbox.template("cli/src");
    let root = sandbox.home.path().join(".seed");
    fs::write(root.join("config.toml"), "[invalid").unwrap();
    #[cfg(unix)]
    {
        sandbox.template("bad\nname");
        sandbox.template(r"bad\path");
        std::os::unix::fs::symlink(root.join("cli"), root.join("link")).unwrap();
    }
    assert_completion(&sandbox, &["app", "--type", ""], "cli\nweb app");
    assert_completion(&sandbox, &["app", "-t", "we"], "web app");
    assert_eq!(sandbox.work.read_dir().unwrap().count(), 0);
}

#[test]
fn completes_git_profiles_without_scaffolding() {
    let sandbox = Sandbox::new();
    sandbox.template("cli");
    let config = sandbox.home.path().join(".seed/config.toml");
    let args = ["app", "-t", "cli", "--git", ""];
    assert_completion(&sandbox, &args, "");
    fs::write(&config, "[invalid").unwrap();
    assert_completion(&sandbox, &args, "");
    fs::write(
        config,
        "[git.profiles.work]\ntype='github'\nowner='org'\n[git.profiles.home]\ntype='local'",
    )
    .unwrap();
    assert_completion(&sandbox, &args, "home\nwork");
    assert_completion(&sandbox, &["app", "-g", "wo"], "work");
    assert_eq!(sandbox.work.read_dir().unwrap().count(), 0);
}

#[cfg(unix)]
#[test]
fn bash_completes_equals_syntax_and_quotes_names() {
    let sandbox = Sandbox::new();
    sandbox.template("web app");
    fs::write(
        sandbox.home.path().join(".seed/config.toml"),
        "[git.profiles.'work$team']\ntype='local'",
    )
    .unwrap();
    assert_cmd::Command::new("bash")
        .current_dir(&sandbox.work)
        .env("HOME", sandbox.home.path())
        .env_remove("BASH_ENV")
        .env("SEED_BIN", assert_cmd::cargo::cargo_bin!("seed"))
        .args([
            "--noprofile",
            "--norc",
            "-c",
            r#"
            seed() { "$SEED_BIN" "$@"; }
            eval "$(SEED_COMPLETE=bash seed)"
            complete -p seed > /dev/null
            COMP_WORDS=(seed app --type = we)
            COMP_CWORD=4
            _seed_complete seed we =
            printf '%s\n' "${COMPREPLY[@]}"
            COMP_WORDS=(seed app --type=we)
            COMP_CWORD=2
            _seed_complete seed we app
            printf '%s\n' "${COMPREPLY[@]}"
            COMP_WORDS=(seed app -D key = value --git = w)
            COMP_CWORD=8
            _seed_complete seed w =
            printf '%s\n' "${COMPREPLY[@]}"
        "#,
        ])
        .assert()
        .success()
        .stdout("web\\ app\nweb\\ app\nwork\\$team\n")
        .stderr("");
}
