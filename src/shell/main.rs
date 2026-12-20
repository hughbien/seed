mod completion;
mod copy;
mod git;
mod scan;
mod stage;

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::{env, fs};

use clap::{CommandFactory, Parser, builder::NonEmptyStringValueParser, error::ErrorKind};
use seed_core::{
    GitConfigError, GitProfile, GitRequest, ProjectName, ProjectPlan, TemplateName, TemplateVars,
};

#[derive(Parser)]
#[command(version, about = "Scaffold new projects from templates")]
struct Cli {
    /// Name of the new project
    #[arg(value_name = "PROJECT")]
    project_name: ProjectName,

    /// Name of a template directory under ~/.seed
    #[arg(short = 't', long = "type", value_name = "TYPE")]
    template_name: TemplateName,

    /// Set vars.KEY to a string (=) or JSON value (:=). Repeat for each key
    #[arg(short = 'D', long = "data", value_name = "KEY=VALUE|KEY:=JSON")]
    data: Vec<String>,

    /// Initialize a git repository
    #[arg(short, long, value_name = "PROFILE", value_parser = NonEmptyStringValueParser::new())]
    git: Option<Option<String>>,

    /// Use custom config file, defaults to ~/.seed/config.toml
    #[arg(short, long, value_name = "PATH", requires = "git")]
    config: Option<PathBuf>,
}

fn main() -> ExitCode {
    if let Some(status) = completion::complete() {
        return status;
    }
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

fn templates_dir() -> Option<PathBuf> {
    env::home_dir().map(|home| home.join(".seed"))
}

fn run(cli: Cli, vars: &TemplateVars) -> Result<(), String> {
    let templates = templates_dir().ok_or("could not determine the home directory")?;
    let cwd = env::current_dir().map_err(|e| format!("cannot read the working directory: {e}"))?;
    let profile = resolve_profile(&cli, &templates)?;
    let destination = cwd.join(cli.project_name.as_str());
    if profile.is_some() {
        stage::check_destination(&destination)?;
    }
    let source = templates.join(cli.template_name.as_str());
    let entries = scan::inventory(&source, &cwd)?;
    let plan = ProjectPlan::try_new(cli.template_name, cli.project_name, entries)
        .map_err(|e| e.to_string())?;
    if profile.is_some() {
        plan.validate_for_git().map_err(|e| e.to_string())?;
    }
    let prepared = copy::prepare(&plan, vars, &source, profile.as_ref().map(GitProfile::name))?;
    match profile {
        Some(profile) => git::create(profile.plan(), prepared, &destination),
        None => prepared.create(&destination),
    }
}

fn resolve_profile(cli: &Cli, templates: &Path) -> Result<Option<GitProfile>, String> {
    let request = match &cli.git {
        None => return Ok(None),
        Some(None) => GitRequest::Default,
        Some(Some(name)) => GitRequest::Named(name),
    };
    let default_path = templates.join("config.toml");
    let path = cli.config.as_deref().unwrap_or(&default_path);
    let text = fs::read_to_string(path)
        .map_err(|e| format!("cannot read Git configuration '{}': {e}", path.display()))?;
    match GitProfile::resolve(&text, request, &cli.project_name) {
        Ok(profile) => Ok(Some(profile)),
        Err(e @ GitConfigError::UnknownProfile { .. }) => Cli::command()
            .error(ErrorKind::ValueValidation, e.to_string())
            .exit(),
        Err(e) => Err(format!(
            "invalid Git configuration '{}': {e}",
            path.display()
        )),
    }
}
