use std::collections::BTreeMap;
use std::fs;
use std::io::{self, Write};

use seed_core::{GitProfile, TemplateName, TypeDoc, type_docs};

pub enum Request {
    Types(Option<TemplateName>),
    Git,
}

pub fn show(request: Request) -> Result<(), String> {
    let root = crate::templates_dir().ok_or("could not determine the home directory")?;
    let path = root.join("config.toml");
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(e) if e.kind() == io::ErrorKind::NotFound => String::new(),
        Err(e) => {
            return Err(format!(
                "cannot read configuration '{}': {e}",
                path.display()
            ));
        }
    };
    let output = match request {
        Request::Git => {
            let profiles = GitProfile::summaries(&text)
                .map_err(|e| format!("invalid Git configuration '{}': {e}", path.display()))?;
            git_profiles(&profiles)
        }
        Request::Types(selected) => {
            let mut docs = type_docs(&text)
                .map_err(|e| format!("invalid configuration '{}': {e}", path.display()))?;
            let names = crate::scan::template_names(&root)
                .map_err(|e| format!("cannot read directory '{}': {e}", root.display()))?;
            if let Some(name) = selected {
                if !names.iter().any(|n| n == name.as_str()) {
                    return Err(format!(
                        "unknown project type '{}'. Run seed -l to list available types.",
                        name.as_str().escape_debug()
                    ));
                }
                let doc = docs.remove(name.as_str()).unwrap_or_default();
                describe(name.as_str(), &doc)
            } else {
                project_types(&names, &docs)
            }
        }
    };
    match io::stdout().lock().write_all(output.as_bytes()) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::BrokenPipe => Ok(()),
        Err(e) => Err(format!("cannot write listing: {e}")),
    }
}

fn project_types(names: &[String], docs: &BTreeMap<String, TypeDoc>) -> String {
    if names.is_empty() {
        return "Project types\n\n  No project types found in ~/.seed/.\n".into();
    }
    let entries = names.iter().map(|name| {
        let description = docs.get(name).map_or("", |doc| doc.description.as_str());
        (name.as_str(), description)
    });
    format!(
        "Project types\n\n{}\nRun seed -l <TYPE> to see available variables.\n",
        rows(entries)
    )
}

fn describe(name: &str, doc: &TypeDoc) -> String {
    let mut output = format!("{name}\n");
    if !doc.description.is_empty() {
        output.push_str(&format!(
            "\n  {}\n",
            doc.description.replace(char::is_control, " ")
        ));
    }
    if !doc.vars.is_empty() {
        output.push_str("\nVariables\n\n");
        output.push_str(&rows(
            doc.vars.iter().map(|(k, v)| (k.as_str(), v.as_str())),
        ));
    }
    output.push_str(&format!(
        "\nUsage\n\n  seed <PROJECT> {} [-D KEY=VALUE]...\n",
        type_option(name)
    ));
    if doc.vars.len() > 1 {
        output.push_str("\n  Use KEY=VALUE for strings and KEY:=JSON for JSON values.\n");
    }
    output
}

fn type_option(name: &str) -> String {
    let argument = if name
        .chars()
        .all(|c| c.is_alphanumeric() || "._-".contains(c))
    {
        name.to_owned()
    } else {
        format!("'{}'", name.replace('\'', "'\\''"))
    };
    if name.starts_with('-') {
        format!("--type={argument}")
    } else {
        format!("-t {argument}")
    }
}

fn git_profiles(profiles: &BTreeMap<String, String>) -> String {
    let entries = if profiles.is_empty() {
        "  No Git profiles configured in ~/.seed/config.toml.\n".into()
    } else {
        rows(profiles.iter().map(|(k, v)| (k.as_str(), v.as_str())))
    };
    format!("Git profiles\n\n{entries}\nUsage\n\n  seed <PROJECT> -t <TYPE> --git [PROFILE]\n")
}

fn rows<'a>(entries: impl Iterator<Item = (&'a str, &'a str)> + Clone) -> String {
    let width = entries
        .clone()
        .filter(|(_, value)| !value.is_empty())
        .map(|(name, _)| name.chars().count())
        .max()
        .unwrap_or_default();
    let mut output = String::new();
    for (name, value) in entries {
        let name = name.replace(char::is_control, " ");
        if value.is_empty() {
            output.push_str(&format!("  {name}\n"));
        } else {
            let value = value.replace(char::is_control, " ");
            output.push_str(&format!("  {name:width$}    {value}\n"));
        }
    }
    output
}
