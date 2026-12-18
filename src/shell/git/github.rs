use std::path::Path;

use seed_core::Visibility;
use serde::Deserialize;

use super::{Remote, checked, command, git, run};
use crate::copy::PreparedProject;

pub(super) fn create(
    work: &Path,
    repository: &str,
    visibility: Visibility,
    project: PreparedProject<'_>,
    remote: &mut Remote,
) -> Result<(), String> {
    let flag = match visibility {
        Visibility::Private => "--private",
        Visibility::Public => "--public",
        Visibility::Internal => "--internal",
    };

    // Commit before any user files exist, then verify the exact tree to be pushed.
    git(work, &["commit", "--allow-empty", "-m", "Initial commit"])
        .map_err(|e| format!("{e}. Check your Git identity and signing configuration."))?;
    if !git(work, &["ls-tree", "-r", "HEAD"])?.is_empty() {
        return Err("refusing to push a nonempty initial commit".into());
    }
    let commit = git_value(work, &["rev-parse", "HEAD"])?;
    let branch = git_value(work, &["symbolic-ref", "HEAD"])?;
    project.write_into(work)?;

    *remote = Remote::Attempted(repository.to_owned());
    let output = run(
        command(work, "gh").args([
            "repo",
            "create",
            repository,
            "--source=.",
            "--remote=origin",
            flag,
            "--push",
        ]),
        "gh repo create",
    )?;
    let created = created_repository(&output.stdout, repository);
    if let Some((_, name)) = created {
        *remote = Remote::Created(name.to_owned());
    }
    if !output.status.success() {
        return Err(format!(
            "gh repo create --push failed ({}). Check authentication, repository name and permissions.",
            output.status
        ));
    }
    let (host, name) = created.ok_or("cannot verify the GitHub repository returned by gh")?;
    let origin = git_value(work, &["remote", "get-url", "origin"])?;
    let base = origin.strip_suffix(".git").unwrap_or(&origin);
    if !base.eq_ignore_ascii_case(&format!("https://{host}/{name}"))
        && !base.eq_ignore_ascii_case(&format!("git@{host}:{name}"))
        && !base.eq_ignore_ascii_case(&format!("ssh://git@{host}/{name}"))
    {
        return Err("GitHub origin does not match the created repository".into());
    }

    // Reuse gh authentication for private HTTPS repos without editing the user's Git config.
    let refs = checked(
        command(work, "git").args([
            "-c",
            "credential.helper=",
            "-c",
            "credential.helper=!gh auth git-credential",
            "ls-remote",
            "--refs",
            "origin",
        ]),
        "git ls-remote",
    )?;
    if refs != format!("{commit}\t{branch}\n").as_bytes() {
        return Err("GitHub refs do not match the empty initial commit".into());
    }
    disable_features(work, host, name)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Repository {
    id: String,
    name_with_owner: String,
}

fn disable_features(work: &Path, host: &str, name: &str) -> Result<(), String> {
    // Use the verified URL even when gh chose the owner or a non-default host.
    let output = checked(
        command(work, "gh").args([
            "repo",
            "view",
            &format!("https://{host}/{name}"),
            "--json",
            "id,nameWithOwner",
        ]),
        "gh repo view",
    )?;
    let repo: Repository = serde_json::from_slice(&output)
        .map_err(|_| "invalid repository returned by gh repo view")?;
    if repo.id.is_empty() || !repo.name_with_owner.eq_ignore_ascii_case(name) {
        return Err("cannot verify the GitHub repository before disabling features".into());
    }

    let query = "query=mutation($id: ID!) {
        updateRepository(input: {
            repositoryId: $id
            hasWikiEnabled: false
            hasIssuesEnabled: false
            hasSponsorshipsEnabled: false
            hasDiscussionsEnabled: false
            hasProjectsEnabled: false
            hasPullRequestsEnabled: false
        }) {
            repository { id }
        }
    }";
    let updated = checked(
        command(work, "gh").args([
            "api",
            "graphql",
            "--hostname",
            host,
            "-f",
            &format!("id={}", repo.id),
            "-f",
            query,
            "--jq",
            ".data.updateRepository.repository.id",
        ]),
        "gh api graphql to disable repository features",
    )?;
    if updated.trim_ascii() != repo.id.as_bytes() {
        return Err("cannot verify the GitHub repository feature update".into());
    }
    Ok(())
}

fn git_value(work: &Path, args: &[&str]) -> Result<String, String> {
    String::from_utf8(git(work, args)?)
        .map(|s| s.trim().to_owned())
        .map_err(|_| format!("invalid output from git {}", args[0]))
}

fn created_repository<'a>(stdout: &'a [u8], expected: &str) -> Option<(&'a str, &'a str)> {
    // gh prints the URL on its own line. Git can also print localized push status to stdout.
    let mut urls = stdout
        .split(|&byte| byte == b'\n')
        .filter_map(|line| line.trim_ascii().strip_prefix(b"https://"));
    let url = std::str::from_utf8(urls.next()?).ok()?;
    if urls.next().is_some() {
        return None;
    }
    let (host, full_name) = url.split_once('/')?;
    let (owner, name) = full_name.split_once('/')?;
    if owner.is_empty() || name.contains('/') || full_name.contains(char::is_control) {
        return None;
    }
    let actual = if expected.contains('/') {
        full_name
    } else {
        name
    };
    actual
        .eq_ignore_ascii_case(expected)
        .then_some((host, full_name))
}
