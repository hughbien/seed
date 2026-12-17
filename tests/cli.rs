use assert_cmd::cargo::cargo_bin_cmd;
use predicates::str::contains;

#[test]
fn prints_greeting_to_stdout() {
    cargo_bin_cmd!()
        .assert()
        .success()
        .stdout("Hello World\n")
        .stderr("");
}

#[test]
fn help_shows_usage_and_options() {
    for flag in ["-h", "--help"] {
        cargo_bin_cmd!()
            .arg(flag)
            .assert()
            .success()
            .stdout(contains("Usage: seed"))
            .stdout(contains("--help"))
            .stderr("");
    }
}

#[test]
fn version_matches_the_package() {
    cargo_bin_cmd!()
        .arg("--version")
        .assert()
        .success()
        .stdout(concat!("seed ", env!("CARGO_PKG_VERSION"), "\n"))
        .stderr("");
}

#[test]
fn unknown_flag_reports_an_error_on_stderr() {
    cargo_bin_cmd!()
        .arg("--unknown")
        .assert()
        .code(2)
        .stdout("")
        .stderr(contains("--unknown"));
}
