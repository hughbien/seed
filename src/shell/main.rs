mod completion;
mod copy;
mod git;
mod list;
mod scan;
mod stage;

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::str::FromStr;
use std::{env, fs};

use clap::{CommandFactory, Parser, builder::NonEmptyStringValueParser, error::ErrorKind};
use seed_core::{
    GitConfigError, GitProfile, GitRequest, NameError, ProjectName, ProjectPlan, TemplateName,
    TemplateVars,
};

#[derive(Parser)]
#[command(
    version,
    about = "Scaffold new projects from templates",
    override_usage = "seed <PROJECT> --type <TYPE> [OPTIONS]
       seed --list [<TYPE>]
       seed --list --git"
)]
struct Cli {
    /// Name of the new project, or a template name with --list
    #[arg(value_name = "PROJECT", required_unless_present = "list")]
    name: Option<String>,

    /// Name of a template directory under ~/.seed
    #[arg(
        short = 't',
        long = "type",
        value_name = "TYPE",
        required_unless_present = "list"
    )]
    template_name: Option<TemplateName>,

    /// Set vars.KEY to a string (=) or JSON value (:=). Repeat for each key
    #[arg(short = 'D', long = "data", value_name = "KEY=VALUE|KEY:=JSON")]
    data: Vec<String>,

    /// Initialize a git repository
    #[arg(short, long, value_name = "PROFILE", value_parser = NonEmptyStringValueParser::new())]
    git: Option<Option<String>>,

    /// List project types, show variables for <TYPE>, or list Git profiles (-g)
    #[arg(short, long, conflicts_with_all = ["template_name", "data"])]
    list: bool,
}

fn main() -> ExitCode {
    if let Some(status) = completion::complete() {
        return status;
    }
    match run(Cli::parse()) {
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

fn parse_name<T: FromStr<Err = NameError>>(name: &str) -> T {
    name.parse::<T>().unwrap_or_else(|e| {
        Cli::command()
            .error(
                ErrorKind::ValueValidation,
                format!("invalid name '{}': {e}", name.escape_debug()),
            )
            .exit()
    })
}

fn run(cli: Cli) -> Result<(), String> {
    if cli.list {
        let request = match (cli.name, cli.git) {
            (name, None) => list::Request::Types(name.as_deref().map(parse_name)),
            (None, Some(None)) => list::Request::Git,
            (_, Some(_)) => Cli::command()
                .error(
                    ErrorKind::ArgumentConflict,
                    "--list --git takes no template or profile name",
                )
                .exit(),
        };
        return list::show(request);
    }

    let (Some(name), Some(template_name)) = (cli.name, cli.template_name) else {
        unreachable!("clap requires a project and --type unless --list is present")
    };
    let project_name = parse_name(&name);
    let vars = TemplateVars::parse(&cli.data).unwrap_or_else(|e| {
        Cli::command()
            .error(ErrorKind::ValueValidation, format!("invalid --data: {e}"))
            .exit()
    });
    let git = cli.git.as_ref().map(|name| {
        name.as_deref()
            .map_or(GitRequest::Default, GitRequest::Named)
    });
    scaffold(project_name, template_name, &vars, git)
}

fn scaffold(
    project_name: ProjectName,
    template_name: TemplateName,
    vars: &TemplateVars,
    git: Option<GitRequest<'_>>,
) -> Result<(), String> {
    let templates = templates_dir().ok_or("could not determine the home directory")?;
    let cwd = env::current_dir().map_err(|e| format!("cannot read the working directory: {e}"))?;
    let profile = git
        .map(|request| resolve_profile(request, &project_name, &templates))
        .transpose()?;
    let destination = cwd.join(project_name.as_str());
    if profile.is_some() {
        stage::check_destination(&destination)?;
    }
    let source = templates.join(template_name.as_str());
    let entries = scan::inventory(&source, &cwd)?;
    let plan =
        ProjectPlan::try_new(template_name, project_name, entries).map_err(|e| e.to_string())?;
    if profile.is_some() {
        plan.validate_for_git().map_err(|e| e.to_string())?;
    }
    let prepared = copy::prepare(&plan, vars, &source, profile.as_ref().map(GitProfile::name))?;
    match profile {
        Some(profile) => git::create(profile.plan(), prepared, &destination),
        None => prepared.create(&destination),
    }
}

fn resolve_profile(
    request: GitRequest<'_>,
    project: &ProjectName,
    templates: &Path,
) -> Result<GitProfile, String> {
    let path = templates.join("config.toml");
    let text = fs::read_to_string(&path)
        .map_err(|e| format!("cannot read Git configuration '{}': {e}", path.display()))?;
    match GitProfile::resolve(&text, request, project) {
        Ok(profile) => Ok(profile),
        Err(e @ GitConfigError::UnknownProfile { .. }) => Cli::command()
            .error(ErrorKind::ValueValidation, e.to_string())
            .exit(),
        Err(e) => Err(format!(
            "invalid Git configuration '{}': {e}",
            path.display()
        )),
    }
}
