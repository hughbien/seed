mod copy;
mod scan;

use std::env;
use std::process::ExitCode;

use clap::{CommandFactory, Parser, error::ErrorKind};
use seed_core::{ProjectName, ProjectPlan, TemplateName, TemplateVars};

#[derive(Parser)]
#[command(
    version,
    about = "Create a project by rendering .j2 templates and copying other files",
    after_help = "Example: seed hello_world --type cli -D 'author=Hugh Bien' -D 'tests:=false'"
)]
struct Cli {
    /// Name of the new directory in the current working directory
    #[arg(value_name = "PROJECT")]
    project_name: ProjectName,

    /// Name of a template directory under ~/.seed
    #[arg(short = 't', long = "type", value_name = "TYPE")]
    template_name: TemplateName,

    /// Set vars.KEY to a string (=) or JSON value (:=). Repeat for each key
    #[arg(short = 'D', long = "data", value_name = "KEY=VALUE|KEY:=JSON")]
    data: Vec<String>,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let vars = TemplateVars::parse(&cli.data).unwrap_or_else(|e| {
        Cli::command()
            .error(ErrorKind::ValueValidation, format!("invalid --data: {e}"))
            .exit()
    });
    match run(cli, &vars) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("seed: {message}");
            ExitCode::FAILURE
        }
    }
}

fn run(cli: Cli, vars: &TemplateVars) -> Result<(), String> {
    let home = env::home_dir().ok_or("could not determine the home directory")?;
    let cwd = env::current_dir().map_err(|e| format!("cannot read the working directory: {e}"))?;
    let templates = home.join(".seed");
    let source = templates.join(cli.template_name.as_str());
    let entries = scan::inventory(&source, &cwd)?;
    let plan = ProjectPlan::try_new(cli.template_name, cli.project_name, entries)
        .map_err(|e| e.to_string())?;
    copy::execute(&plan, vars, &templates, &cwd)
}
