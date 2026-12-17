mod copy;
mod scan;

use std::env;
use std::process::ExitCode;

use clap::Parser;
use seed_core::{ProjectName, ProjectPlan, TemplateName};

#[derive(Parser)]
#[command(
    version,
    about = "Copy a template into a new project directory",
    after_help = "Example: seed hello_world --type cli"
)]
struct Cli {
    /// Name of the new directory in the current working directory
    #[arg(value_name = "PROJECT")]
    project_name: ProjectName,

    /// Name of a template directory under ~/.seed
    #[arg(short = 't', long = "type", value_name = "TYPE")]
    template_name: TemplateName,
}

fn main() -> ExitCode {
    match run(Cli::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("seed: {message}");
            ExitCode::FAILURE
        }
    }
}

fn run(cli: Cli) -> Result<(), String> {
    let home = env::home_dir().ok_or("could not determine the home directory")?;
    let cwd = env::current_dir().map_err(|e| format!("cannot read the working directory: {e}"))?;
    let templates = home.join(".seed");
    let source = templates.join(cli.template_name.as_str());
    let entries = scan::inventory(&source, &cwd)?;
    let plan = ProjectPlan::try_new(cli.template_name, cli.project_name, entries)
        .map_err(|e| e.to_string())?;
    copy::execute(&plan, &templates, &cwd)
}
