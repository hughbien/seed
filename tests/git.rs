#![cfg(any(target_os = "macos", target_os = "linux"))]

mod common;

use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::Path;
use std::process::Command;
use std::{env, fs};

use common::Sandbox;
use predicates::prelude::PredicateBooleanExt;
use predicates::str::contains;

const CONFIG: &str = r#"
[git]
default = "ssh"
[git.profiles.local]
type = "local"
[git.profiles.ssh]
type = "ssh"
url = "me@seed.invalid:git/{{project}}"
[git.profiles.private]
type = "github"
[git.profiles.public]
type = "github"
visibility = "public"
[git.profiles.work]
type = "github"
owner = "org"
visibility = "internal"
"#;

fn executable(path: &Path, script: &str) {
    fs::write(path, script).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o700)).unwrap();
}

fn fixture() -> Sandbox {
    let sandbox = Sandbox::new();
    let home = sandbox.home.path();
    let source = sandbox.template("cli");
    fs::write(
        source.join("README.md.j2"),
        "{{ project }}:{{ git }}:{{ vars.git }}",
    )
    .unwrap();
    fs::write(source.join("plain"), "original").unwrap();
    fs::write(source.join(".gitignore"), ".env\n").unwrap();
    fs::write(source.join(".env"), "local only").unwrap();
    fs::write(home.join(".seed/config.toml"), CONFIG).unwrap();
    fs::create_dir_all(home.join("server/git")).unwrap();
    fs::create_dir(home.join("bin")).unwrap();
    for (tool, script) in [
        ("ssh", include_str!("fixtures/ssh.sh")),
        ("scp", include_str!("fixtures/scp.sh")),
        ("gh", include_str!("fixtures/gh.sh")),
    ] {
        executable(&home.join("bin").join(tool), script);
    }
    fs::write(home.join(".gitconfig"), "[init]\n defaultBranch = main\n").unwrap();
    sandbox
}

impl Sandbox {
    fn scaffold(&self) -> assert_cmd::Command {
        let home = self.home.path();
        let system_path = env::var_os("PATH").unwrap();
        let path = env::join_paths(
            [Path::new(".").to_owned(), home.join("bin")]
                .into_iter()
                .chain(env::split_paths(&system_path)),
        )
        .unwrap();
        let mut cmd = self.seed();
        cmd.env_clear()
            .env("PATH", path)
            .env("HOME", home)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_ALLOW_PROTOCOL", "file:ssh")
            .env("GIT_AUTHOR_NAME", "Test")
            .env("GIT_AUTHOR_EMAIL", "test@example.invalid")
            .env("GIT_COMMITTER_NAME", "Test")
            .env("GIT_COMMITTER_EMAIL", "test@example.invalid")
            .env("FAULT", "")
            .args(["hello", "-t", "cli", "-D", "git=separate", "--git"]);
        cmd
    }

    fn calls(&self) -> String {
        fs::read_to_string(self.home.path().join("calls")).unwrap_or_default()
    }

    fn assert_no_project(&self) {
        assert_eq!(self.work.read_dir().unwrap().count(), 0);
    }

    fn assert_files(&self, profile: &str) {
        let project = self.work.join("hello");
        assert_eq!(self.work.read_dir().unwrap().count(), 1);
        assert_eq!(
            fs::read_to_string(project.join("README.md")).unwrap(),
            format!("hello:{profile}:separate")
        );
        assert_eq!(fs::read(project.join("plain")).unwrap(), b"original");
        assert_eq!(fs::read(project.join(".env")).unwrap(), b"local only");
        assert_eq!(git(&project, &["ls-files", "--stage"]), "");
    }
}

fn git(repo: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .env_clear()
        .env("PATH", env::var_os("PATH").unwrap())
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .current_dir(repo)
        .args(args)
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    String::from_utf8(output.stdout)
        .unwrap()
        .trim_end()
        .to_owned()
}

#[test]
fn short_git_and_config_flags_select_default_and_named_profiles() {
    for (profile, expected) in [(None, "offline"), (Some("local"), "local")] {
        let sandbox = fixture();
        let config = sandbox.home.path().join("custom.toml");
        fs::write(
            &config,
            r#"
[git]
default = "offline"
[git.profiles.offline]
type = "local"
[git.profiles.local]
type = "local"
"#,
        )
        .unwrap();
        sandbox
            .seed()
            .args(["hello", "-t", "cli", "-D", "git=separate", "-g"])
            .args(profile)
            .arg("-c")
            .arg(config)
            .assert()
            .success()
            .stdout("")
            .stderr("");
        sandbox.assert_files(expected);
        assert!(sandbox.work.join("hello/.git/HEAD").is_file());
    }
}

#[test]
fn local_init_uses_the_selected_config_and_ignores_inherited_repository_paths() {
    let sandbox = fixture();
    let home = sandbox.home.path();
    let custom = home.join("custom.toml");
    fs::write(&custom, "[git.profiles.offline]\ntype='local'").unwrap();
    fs::write(home.join(".seed/config.toml"), "broken").unwrap();
    let templates = home.join("templates");
    fs::create_dir(&templates).unwrap();
    fs::write(templates.join("marker"), "not a seed file").unwrap();
    sandbox
        .seed()
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_DIR", home.join("outside"))
        .env("GIT_WORK_TREE", home)
        .env("GIT_TEMPLATE_DIR", templates)
        .args([
            "hello",
            "-t",
            "cli",
            "--git=offline",
            "-D",
            "git=separate",
            "--config",
        ])
        .arg(custom)
        .assert()
        .success()
        .stdout("")
        .stderr("");
    sandbox.assert_files("offline");
    let project = sandbox.work.join("hello");
    assert!(project.join(".git/HEAD").is_file());
    assert!(!project.join(".git/marker").exists());
    assert!(!home.join("outside").exists());
    assert_eq!(git(&project, &["remote"]), "");
    assert_eq!(git(&project, &["for-each-ref"]), "");
}

#[test]
fn ssh_clones_the_new_empty_bare_repository_for_explicit_and_default_profiles() {
    for profile in [None, Some("ssh")] {
        let sandbox = fixture();
        sandbox
            .scaffold()
            .args(profile)
            .assert()
            .success()
            .stdout("")
            .stderr("");
        sandbox.assert_files("ssh");
        let project = sandbox.work.join("hello");
        assert_eq!(
            git(&project, &["remote", "get-url", "origin"]),
            "me@seed.invalid:git/hello"
        );
        assert_eq!(git(&project, &["for-each-ref"]), "");
        let bare = sandbox.home.path().join("server/git/hello");
        assert_eq!(git(&bare, &["rev-parse", "--is-bare-repository"]), "true");
        assert_eq!(git(&bare, &["for-each-ref"]), "");
        assert!(!bare.join("plain").exists());
        assert!(
            sandbox
                .calls()
                .starts_with("ssh me@seed.invalid mkdir -m 700 'git/hello'\nscp\n")
        );
    }
}

#[test]
fn github_pushes_one_empty_commit_and_disables_features_for_each_visibility() {
    for (profile, name, flag) in [
        ("private", "hello", "--private"),
        ("public", "hello", "--public"),
        ("work", "org/hello", "--internal"),
    ] {
        let sandbox = fixture();
        let home = sandbox.home.path();
        let hooks = home.join("hooks");
        executable(&sandbox.template("cli").join("gh"), "#!/bin/sh\nexit 99\n");
        fs::create_dir(&hooks).unwrap();
        executable(&hooks.join("pre-commit"), "#!/bin/sh\nexit 12\n");
        fs::write(
            home.join(".gitconfig"),
            format!(
                "[init]\n defaultBranch=main\n[core]\n hooksPath={}\n",
                hooks.display()
            ),
        )
        .unwrap();
        let mut cmd = sandbox.scaffold();
        if profile == "work" {
            fs::write(
                home.join(".seed/config.toml"),
                CONFIG.replace("default = \"ssh\"", "default = \"work\""),
            )
            .unwrap();
        } else {
            cmd.arg(profile);
        }
        cmd.assert().success().stdout("").stderr("");
        sandbox.assert_files(profile);
        let calls = sandbox.calls();
        assert!(calls.starts_with(&format!(
            "gh repo create {name} --source=. --remote=origin {flag} --push\n"
        )));
        assert!(calls.contains("gh repo view https://github.invalid/"));
        assert_eq!(calls.matches("gh api graphql").count(), 1);
        assert!(calls.contains("updateRepository(input:"));
        assert!(calls.contains("repositoryId: $id"));
        for feature in [
            "Wiki",
            "Issues",
            "Sponsorships",
            "Discussions",
            "Projects",
            "PullRequests",
        ] {
            assert!(calls.contains(&format!("has{feature}Enabled: false")));
        }
        let remote = home.join("server/github.git");
        assert_eq!(git(&remote, &["rev-list", "--count", "--all"]), "1");
        assert_eq!(git(&remote, &["ls-tree", "-r", "HEAD"]), "");
        assert_eq!(
            git(&remote, &["rev-parse", "HEAD"]),
            git(&sandbox.work.join("hello"), &["rev-parse", "HEAD"])
        );
    }
}

#[test]
fn occupied_destination_fails_before_any_remote_operation() {
    for kind in ["directory", "file", "symlink"] {
        let sandbox = fixture();
        let dest = sandbox.work.join("hello");
        match kind {
            "directory" => fs::create_dir(&dest).unwrap(),
            "file" => fs::write(&dest, "sentinel").unwrap(),
            _ => symlink("missing", &dest).unwrap(),
        }
        sandbox
            .scaffold()
            .assert()
            .code(1)
            .stdout("")
            .stderr(contains("already exists"));
        assert_eq!(sandbox.calls(), "");
        match kind {
            "directory" => assert_eq!(dest.read_dir().unwrap().count(), 0),
            "file" => assert_eq!(fs::read(&dest).unwrap(), b"sentinel"),
            _ => assert_eq!(fs::read_link(&dest).unwrap(), Path::new("missing")),
        }
    }
}

#[test]
fn template_failures_precede_staging_and_remote_creation() {
    for (filename, reason) in [
        (".git.j2", "reserved .git"),
        ("bad.j2", "undefined"),
        ("nested/.GIT/config", "reserved .git"),
    ] {
        let sandbox = fixture();
        let path = sandbox.template("cli").join(filename);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "{{ missing }}").unwrap();
        sandbox
            .scaffold()
            .assert()
            .code(1)
            .stdout("")
            .stderr(contains(reason));
        sandbox.assert_no_project();
        assert_eq!(sandbox.calls(), "");
    }
}

#[test]
fn missing_tools_and_failed_git_initialization_leave_no_project_or_remote() {
    let sandbox = fixture();
    let home = sandbox.home.path();
    sandbox
        .scaffold()
        .env("PATH", home.join("bin"))
        .assert()
        .code(1)
        .stdout("")
        .stderr(contains("requires 'git'"));
    executable(&home.join("bin/git"), "#!/bin/sh\nexit 3\n");
    for profile in ["local", "ssh", "private"] {
        sandbox
            .scaffold()
            .arg(profile)
            .assert()
            .code(1)
            .stdout("")
            .stderr(contains("git init failed"));
        sandbox.assert_no_project();
        assert_eq!(sandbox.calls(), "");
    }
}

#[test]
fn commit_failure_precedes_github_creation() {
    let sandbox = fixture();
    sandbox
        .scaffold()
        .arg("private")
        .env("GIT_AUTHOR_NAME", "")
        .assert()
        .code(1)
        .stdout("")
        .stderr(contains("git commit failed"));
    sandbox.assert_no_project();
    assert_eq!(sandbox.calls(), "");
}

#[test]
fn ssh_never_uploads_into_an_existing_path_even_if_empty() {
    for kind in ["directory", "file", "symlink"] {
        let sandbox = fixture();
        let path = sandbox.home.path().join("server/git/hello");
        match kind {
            "directory" => fs::create_dir(&path).unwrap(),
            "file" => fs::write(&path, "sentinel").unwrap(),
            _ => symlink("missing", &path).unwrap(),
        }
        sandbox
            .scaffold()
            .assert()
            .code(1)
            .stdout("")
            .stderr(contains("SSH directory creation"));
        sandbox.assert_no_project();
        assert_eq!(
            sandbox.calls(),
            "ssh me@seed.invalid mkdir -m 700 'git/hello'\n"
        );
        match kind {
            "directory" => assert_eq!(path.read_dir().unwrap().count(), 0),
            "file" => assert_eq!(fs::read(&path).unwrap(), b"sentinel"),
            _ => assert_eq!(fs::read_link(&path).unwrap(), Path::new("missing")),
        }
    }
}

#[test]
fn ssh_rejects_git_url_rewrites_before_reserving_the_remote() {
    let sandbox = fixture();
    fs::write(
        sandbox.home.path().join(".gitconfig"),
        "[url \"other.invalid:\"]\n insteadOf = me@seed.invalid:\n",
    )
    .unwrap();
    sandbox
        .scaffold()
        .assert()
        .code(1)
        .stdout("")
        .stderr(contains("redirects"));
    sandbox.assert_no_project();
    assert_eq!(sandbox.calls(), "");
}

#[test]
fn failed_upload_or_nonempty_clone_discards_staging_and_leaves_the_remote() {
    for (fault, reason) in [
        ("upload", "scp upload failed"),
        ("clone", "git clone failed"),
        ("commit", "contains refs"),
        ("tag", "contains refs"),
        ("dotfile", "working directory is not empty"),
        ("late", "SSH repository is not empty"),
    ] {
        let sandbox = fixture();
        sandbox
            .scaffold()
            .env("FAULT", fault)
            .assert()
            .code(1)
            .stdout("")
            .stderr(contains(reason))
            .stderr(contains("me@seed.invalid:git/hello"))
            .stderr(contains("left in place"));
        sandbox.assert_no_project();
        let remote = sandbox.home.path().join("server/git/hello");
        assert!(remote.is_dir());
        assert!(!remote.join(".env").exists());
        if matches!(fault, "commit" | "tag" | "late") {
            assert_eq!(git(&remote, &["rev-list", "--count", "--all"]), "1");
        }
    }
}

#[test]
fn existing_github_repository_is_never_reused() {
    let sandbox = fixture();
    let remote = sandbox.home.path().join("server/github.git");
    fs::create_dir(&remote).unwrap();
    fs::write(remote.join("sentinel"), "preserve").unwrap();
    sandbox
        .scaffold()
        .arg("private")
        .assert()
        .code(1)
        .stdout("")
        .stderr(contains("may already exist"));
    sandbox.assert_no_project();
    assert_eq!(fs::read(remote.join("sentinel")).unwrap(), b"preserve");
    assert_eq!(remote.read_dir().unwrap().count(), 1);
    assert_eq!(sandbox.calls().lines().count(), 1);
}

#[test]
fn github_requires_one_matching_repository_url_even_when_the_push_succeeds() {
    for fault in ["no_url", "wrong_url", "multiple_urls"] {
        let sandbox = fixture();
        sandbox
            .scaffold()
            .arg("private")
            .env("FAULT", fault)
            .assert()
            .code(1)
            .stdout("")
            .stderr(contains("cannot verify the GitHub repository"))
            .stderr(contains("may already exist"))
            .stderr(contains("private-token").not());
        sandbox.assert_no_project();
        assert!(sandbox.home.path().join("server/github.git/HEAD").is_file());
    }
}

#[test]
fn github_failures_preserve_remote_and_report_the_failed_step_without_secrets() {
    for (fault, reason) in [
        ("push", "gh repo create --push failed"),
        ("extra", "refs do not match"),
        ("origin", "origin does not match"),
        ("lookup", "gh repo view failed"),
        ("renamed", "cannot verify the GitHub repository"),
        (
            "update",
            "gh api graphql to disable repository features failed",
        ),
        (
            "wrong_id",
            "cannot verify the GitHub repository feature update",
        ),
    ] {
        let sandbox = fixture();
        sandbox
            .scaffold()
            .arg("private")
            .env("FAULT", fault)
            .assert()
            .code(1)
            .stdout("")
            .stderr(contains(reason))
            .stderr(contains("test/hello"))
            .stderr(contains("left in place"))
            .stderr(contains("private-token").not());
        sandbox.assert_no_project();
        assert_eq!(
            sandbox.calls().contains("gh api graphql"),
            matches!(fault, "update" | "wrong_id")
        );
        assert!(sandbox.home.path().join("server/github.git/HEAD").is_file());
    }
}

#[test]
fn a_late_destination_collision_preserves_the_competing_directory_and_the_remote() {
    let sandbox = fixture();
    sandbox
        .scaffold()
        .arg("private")
        .env("FAULT", "race")
        .assert()
        .code(1)
        .stdout("")
        .stderr(contains("already exists"))
        .stderr(contains("test/hello"));
    assert_eq!(sandbox.work.join("hello").read_dir().unwrap().count(), 0);
    assert_eq!(sandbox.work.read_dir().unwrap().count(), 1);
    assert!(sandbox.home.path().join("server/github.git/HEAD").is_file());
}
