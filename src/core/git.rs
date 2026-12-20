use std::collections::BTreeMap;
use std::fmt;

use serde::Deserialize;

use crate::ProjectName;

/// The shell skips configuration entirely when Git was not requested.
#[derive(Debug, Clone, Copy)]
pub enum GitRequest<'a> {
    Default,
    Named(&'a str),
}

#[derive(Debug)]
pub struct GitProfile {
    name: String,
    plan: GitPlan,
}

#[derive(Debug, PartialEq, Eq)]
pub enum GitPlan {
    Local,
    Ssh {
        host: String,
        path: String,
    },
    Github {
        repository: String,
        visibility: Visibility,
    },
}

#[derive(Debug, Clone, Copy, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Visibility {
    #[default]
    Private,
    Public,
    Internal,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Config {
    git: Settings,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Settings {
    default: Option<String>,
    profiles: BTreeMap<String, Profile>,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "lowercase", deny_unknown_fields)]
enum Profile {
    Local {},
    Ssh {
        url: String,
    },
    Github {
        owner: Option<String>,
        #[serde(default)]
        visibility: Visibility,
    },
}

#[derive(Debug)]
pub enum GitConfigError {
    Invalid(String),
    UnknownProfile {
        name: String,
        available: Vec<String>,
    },
}

impl fmt::Display for GitConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(reason) => f.write_str(reason),
            Self::UnknownProfile { name, available } => {
                write!(
                    f,
                    "unknown --git profile '{name}'. Available profiles: {}",
                    available.join(", ")
                )
            }
        }
    }
}

impl std::error::Error for GitConfigError {}

impl Settings {
    fn parse(text: &str) -> Result<Self, GitConfigError> {
        use GitConfigError::Invalid;

        let config: Config = toml::from_str(text).map_err(|error: toml::de::Error| {
            // Keep configuration lines (which may contain secrets) out of diagnostics.
            let line = error
                .span()
                .map(|span| text[..span.start].matches('\n').count() + 1);
            let location = line.map_or(String::new(), |n| format!(" near line {n}"));
            Invalid(format!("invalid TOML{location}: {}", error.message()))
        })?;
        let Settings { default, profiles } = &config.git;
        if profiles.is_empty()
            || profiles
                .keys()
                .any(|s| s.trim().is_empty() || s.contains(char::is_control))
        {
            return Err(Invalid(
                "git.profiles requires nonempty profile names".into(),
            ));
        }
        if let Some(name) = default
            && !profiles.contains_key(name)
        {
            return Err(Invalid(format!(
                "git.default refers to unknown profile '{name}'"
            )));
        }
        Ok(config.git)
    }
}

impl GitProfile {
    /// List configured names in sorted order without selecting a profile or planning a repository.
    pub fn names(text: &str) -> Result<Vec<String>, GitConfigError> {
        Ok(Settings::parse(text)?.profiles.into_keys().collect())
    }

    /// Resolve both the name visible to templates and the provider settings in one pass.
    pub fn resolve(
        text: &str,
        request: GitRequest<'_>,
        project: &ProjectName,
    ) -> Result<Self, GitConfigError> {
        use GitConfigError::Invalid;

        let Settings {
            default,
            mut profiles,
        } = Settings::parse(text)?;
        let name = match request {
            GitRequest::Default => {
                default.ok_or_else(|| Invalid("missing git.default for --git".into()))?
            }
            GitRequest::Named(name) => name.to_owned(),
        };
        let profile = profiles
            .remove(&name)
            .ok_or_else(|| GitConfigError::UnknownProfile {
                name: name.clone(),
                available: profiles.into_keys().collect(),
            })?;
        let plan = profile
            .plan(project.as_str())
            .map_err(|reason| Invalid(format!("git.profiles.{name}: {reason}")))?;
        Ok(Self { name, plan })
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn plan(&self) -> &GitPlan {
        &self.plan
    }
}

impl Profile {
    fn plan(self, project: &str) -> Result<GitPlan, &'static str> {
        match self {
            Self::Local {} => Ok(GitPlan::Local),
            Self::Ssh { url } => ssh_plan(&url, project),
            Self::Github { owner, visibility } => {
                if !valid_component(project) || project.to_ascii_lowercase().ends_with(".git") {
                    return Err("invalid GitHub repository name");
                }
                let repository = match owner {
                    Some(owner) if valid_component(&owner) => format!("{owner}/{project}"),
                    Some(_) => return Err("invalid GitHub owner"),
                    None if visibility == Visibility::Internal => {
                        return Err("internal visibility requires an organization owner");
                    }
                    None => project.to_owned(),
                };
                Ok(GitPlan::Github {
                    repository,
                    visibility,
                })
            }
        }
    }
}

fn valid_component(s: &str) -> bool {
    !matches!(s, "" | "." | "..")
        && !s.starts_with('-')
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}

fn ssh_plan(url: &str, project: &str) -> Result<GitPlan, &'static str> {
    let (host, pattern) = url
        .split_once(':')
        .ok_or("expected url in [user@]host:path form")?;
    let (user, server) = host
        .split_once('@')
        .map_or((None, host), |(u, s)| (Some(u), s));
    if !valid_component(server) || user.is_some_and(|u| !valid_component(u)) {
        return Err("invalid SSH host or user in url");
    }

    // Only the repository path may vary. Never evaluate general Jinja in a remote command.
    let pattern = pattern.replace("{{ project }}", "{{project}}");
    if pattern.matches("{{project}}").count() != 1 {
        return Err("SSH url path must contain exactly one {{ project }}");
    }
    let path = pattern.replace("{{project}}", project);
    if !valid_component(project) || !path.split('/').all(valid_component) {
        return Err("invalid SSH url path or project name");
    }
    Ok(GitPlan::Ssh {
        host: host.to_owned(),
        path,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn resolve(text: &str, request: GitRequest<'_>) -> Result<GitProfile, GitConfigError> {
        GitProfile::resolve(text, request, &"hello".parse().unwrap())
    }

    #[test]
    fn explicit_profiles_override_the_default_and_keep_their_names() {
        let text = r#"
            [git]
            default = "office"
            [git.profiles.office]
            type = "ssh"
            url = "me@example.org:git/{{ project }}.git"
            [git.profiles.home]
            type = "local"
        "#;
        let profile = resolve(text, GitRequest::Default).unwrap();
        assert_eq!(profile.name(), "office");
        assert_eq!(
            profile.plan(),
            &GitPlan::Ssh {
                host: "me@example.org".into(),
                path: "git/hello.git".into()
            }
        );
        let profile = resolve(text, GitRequest::Named("home")).unwrap();
        assert_eq!(profile.name(), "home");
        assert_eq!(profile.plan(), &GitPlan::Local);
        assert!(matches!(
            resolve(text, GitRequest::Named("Home")),
            Err(GitConfigError::UnknownProfile { .. })
        ));
    }

    #[test]
    fn default_is_optional_only_when_selecting_by_name() {
        let text = "[git.profiles.p]\ntype = 'local'";
        assert!(resolve(text, GitRequest::Default).is_err());
        assert!(resolve(text, GitRequest::Named("p")).is_ok());
        let invalid = format!("git.default = 'missing'\n{text}");
        assert!(resolve(&invalid, GitRequest::Default).is_err());
    }

    #[test]
    fn lists_profile_names_without_a_default_or_project() {
        let text = r#"
            [git.profiles."work.team"]
            type = "github"
            [git.profiles.home]
            type = "local"
        "#;
        assert_eq!(GitProfile::names(text).unwrap(), ["home", "work.team"]);
        assert!(GitProfile::names("[git.profiles.'']\ntype = 'local'").is_err());
    }

    #[test]
    fn github_visibility_and_owner_are_independent_of_profile_name() {
        for (options, repository, visibility) in [
            ("", "hello", Visibility::Private),
            ("visibility='public'", "hello", Visibility::Public),
            (
                "owner='team'\nvisibility='private'",
                "team/hello",
                Visibility::Private,
            ),
            (
                "owner='team'\nvisibility='internal'",
                "team/hello",
                Visibility::Internal,
            ),
        ] {
            let text = format!("[git.profiles.p]\ntype='github'\n{options}");
            assert_eq!(
                resolve(&text, GitRequest::Named("p")).unwrap().plan(),
                &GitPlan::Github {
                    repository: repository.into(),
                    visibility
                }
            );
        }
    }

    #[test]
    fn rejects_incomplete_profiles_and_fields_for_the_wrong_provider() {
        for fields in [
            "type='hosted'",
            "type='local'\nurl='example'",
            "type='ssh'",
            "type='github'\nowner='../other'",
            "type='github'\nvisibility='internal'",
            "type='github'\nvisibility='hidden'",
            "type='github'\nvisiblity='public'",
        ] {
            let text = format!("[git.profiles.p]\n{fields}");
            assert!(resolve(&text, GitRequest::Named("p")).is_err(), "{fields}");
        }
    }

    #[test]
    fn restricts_ssh_interpolation_to_one_safe_path() {
        assert!(ssh_plan("host:git/{{project}}", "app-v1").is_ok());
        for url in [
            "host:fixed",
            "host:{{project}}/{{project}}",
            "{{project}}:{{project}}",
            "host:{{vars.path}}",
            "-host:{{project}}",
            "a@b@c:{{project}}",
            "host:/git/{{project}}",
            "host:../{{project}}",
            "host:git//{{project}}",
            "host:git/{{project}};bad",
            "host:git/$(cmd)/{{project}}",
        ] {
            assert!(ssh_plan(url, "app").is_err(), "{url}");
        }
        for name in ["-x", "..", "new app", "a'b", "a\nb", "$(cmd)", "a:b"] {
            assert!(ssh_plan("host:git/{{project}}", name).is_err(), "{name}");
        }
    }
}
