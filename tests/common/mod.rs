use std::{fs, path::PathBuf};

use assert_cmd::{Command, cargo::cargo_bin_cmd};
use tempfile::{TempDir, tempdir};

pub struct Sandbox {
    pub home: TempDir,
    pub work: PathBuf,
}

impl Sandbox {
    pub fn new() -> Self {
        let home = tempdir().unwrap();
        let work = home.path().join("work");
        fs::create_dir(&work).unwrap();
        Self { home, work }
    }

    pub fn template(&self, name: &str) -> PathBuf {
        let path = self.home.path().join(".seed").join(name);
        fs::create_dir_all(&path).unwrap();
        path
    }

    pub fn seed(&self) -> Command {
        let mut cmd = cargo_bin_cmd!();
        cmd.current_dir(&self.work)
            .env("HOME", self.home.path())
            .env("USERPROFILE", self.home.path());
        cmd
    }
}
