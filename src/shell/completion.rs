use std::io::{self, Write};
use std::path::PathBuf;
use std::process::ExitCode;
use std::{env, fs};

use clap::CommandFactory;
use clap_complete::{ArgValueCandidates, CompleteEnv, CompletionCandidate};
use seed_core::{GitProfile, TemplateName};

use crate::{Cli, templates_dir};

pub fn complete() -> Option<ExitCode> {
    // Bash splits options at '=' and needs shell quoting for the returned values.
    if env::var_os("SEED_COMPLETE")? == "bash" && env::args_os().len() == 1 {
        return Some(match io::stdout().write_all(include_bytes!("seed.bash")) {
            Ok(()) => ExitCode::SUCCESS,
            Err(_) => ExitCode::FAILURE,
        });
    }
    CompleteEnv::with_factory(|| {
        Cli::command()
            .mut_arg("template_name", |arg| {
                arg.add(ArgValueCandidates::new(templates))
            })
            // Prefer profile names over flag suggestions after a bare --git.
            .mut_arg("git", |arg| {
                arg.num_args(1).add(ArgValueCandidates::new(profiles))
            })
    })
    .var("SEED_COMPLETE")
    .complete();
    None
}

fn templates() -> Vec<CompletionCandidate> {
    let Some(entries) = templates_dir().and_then(|dir| fs::read_dir(dir).ok()) else {
        return Vec::new();
    };
    let mut candidates = Vec::new();
    for entry in entries {
        let Ok(entry) = entry else { continue };
        if !entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            continue;
        }
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        if !name.contains(char::is_control) && name.parse::<TemplateName>().is_ok() {
            candidates.push(CompletionCandidate::new(name));
        }
    }
    candidates.sort();
    candidates
}

fn profiles() -> Vec<CompletionCandidate> {
    // The shell calls `seed -- seed ...` with a possibly incomplete command line.
    let path = Cli::command()
        .ignore_errors(true)
        .try_get_matches_from(env::args_os().skip(2))
        .ok()
        .and_then(|mut args| args.remove_one::<PathBuf>("config"))
        .or_else(|| templates_dir().map(|dir| dir.join("config.toml")));
    let Some(text) = path
        .filter(|p| p.is_file())
        .and_then(|p| fs::read_to_string(p).ok())
    else {
        return Vec::new();
    };
    GitProfile::names(&text)
        .unwrap_or_default()
        .into_iter()
        .map(CompletionCandidate::new)
        .collect()
}
