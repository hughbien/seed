use std::io::{self, Write};
use std::process::ExitCode;
use std::{env, fs};

use clap::{ArgAction, CommandFactory, Parser};
use clap_complete::{ArgValueCandidates, CompleteEnv, CompletionCandidate};
use seed_core::GitProfile;

use crate::{Cli, scan, templates_dir};

pub fn complete() -> Option<ExitCode> {
    // Bash splits options at '=' and needs shell quoting for the returned values.
    if env::var_os("SEED_COMPLETE")? == "bash" && env::args_os().len() == 1 {
        return Some(match io::stdout().write_all(include_bytes!("seed.bash")) {
            Ok(()) => ExitCode::SUCCESS,
            Err(_) => ExitCode::FAILURE,
        });
    }
    CompleteEnv::with_factory(command)
        .var("SEED_COMPLETE")
        .complete();
    None
}

fn command() -> clap::Command {
    // The shell passes `seed -- seed ...`. Keep combined flags such as -lg intact,
    // but don't parse the template prefix as an argument that's already complete.
    let mut words: Vec<_> = env::args_os().skip(2).collect();
    let flag = words
        .last()
        .is_some_and(|word| word.as_encoded_bytes().starts_with(b"-"));
    if !flag {
        words.pop();
    }
    if let Ok(cli) = Cli::try_parse_from(words)
        && cli.list
    {
        if flag || cli.git.is_some() || cli.name.is_some() {
            return clap::Command::new("seed").disable_help_flag(true);
        }
        // Prefer template names over flags after --list and a space.
        return Cli::command().mut_arg("list", |arg| {
            arg.action(ArgAction::Set)
                .num_args(1)
                .add(ArgValueCandidates::new(templates))
        });
    }
    Cli::command()
        .mut_arg("template_name", |arg| {
            arg.add(ArgValueCandidates::new(templates))
        })
        // Prefer profile names over flag suggestions after a bare --git.
        .mut_arg("git", |arg| {
            arg.num_args(1).add(ArgValueCandidates::new(profiles))
        })
}

fn templates() -> Vec<CompletionCandidate> {
    templates_dir()
        .and_then(|dir| scan::template_names(&dir).ok())
        .unwrap_or_default()
        .into_iter()
        .map(CompletionCandidate::new)
        .collect()
}

fn profiles() -> Vec<CompletionCandidate> {
    let Some(text) = templates_dir()
        .map(|dir| dir.join("config.toml"))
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
