# List project types, variables, and `--git` profiles

Add `--list` (`-l`) to help users discover which project types and Git profiles are available
and which variables they can pass to a template. Keep `--help` focused on how to use Seed.

## Configuration

Add an optional `[types]` table alongside the existing `[git]` table in `~/.seed/config.toml`.
Each type can have a short `description` and a `vars` table mapping variable names to plain-text
descriptions. Include defaults, expected values, and whether a variable is optional in the
description when useful.

```toml
[types.cli]
description = "Rust CLI with a functional core and imperative shell"

[types.cli.vars]
name = "Default name to greet. Defaults to World."

[types.web]
description = "Static website with HTML, CSS, and JavaScript"

[types.web.vars]
title = "Website title"
author = "Author name"
analytics = "Include analytics. Defaults to false."

[git]
default = "ssh"

[git.profiles.local]
type = "local"

[git.profiles.ssh]
type = "ssh"
url = "example.com:git/{{ project }}"

[git.profiles.github]
type = "github"
visibility = "private"
```

Everything under `types` is documentation only.

- Use the same directories under `~/.seed/` as Tab completion to determine available types.
- List types without descriptions by name, even if the config file is missing.
- Ignore entries for types that have no corresponding directory.
- Allow undocumented variables and unused entries in `vars`. Keep `--data` parsing and template
  rendering unchanged. Documented defaults have no effect on rendering.
- Derive Git profile summaries from `git.profiles` and mark the profile named by `git.default`.

## Commands

| Command | Short form | Purpose |
|---------|------------|---------|
| `seed --list` | `seed -l` | List available project types. |
| `seed --list --type cli` | `seed -lt cli` | Describe a project type and its documented variables. |
| `seed --list --git` | `seed -lg` | List available Git profiles. |

Reuse the existing `--type` and `--git` flags and their Tab completion. Listing requires no
project name, creates no files, and runs no Git commands.

Add one line to `seed --help`.

```text
  -l, --list    List project types, variables (-t), or Git profiles (-g)
```

## Example output

### `seed -l`

In this example, `~/.seed/misc/` exists without a matching entry in the config file.

```text
Project types

  cli    Rust CLI with a functional core and imperative shell
  misc
  web    Static website with HTML, CSS, and JavaScript

Run seed -lt <TYPE> to see available variables.
```

### `seed -lt cli`

```text
cli

  Rust CLI with a functional core and imperative shell

Variables

  name    Default name to greet. Defaults to World.

Usage

  seed <PROJECT> -t cli [-D KEY=VALUE]...
```

### `seed -lt web`

```text
web

  Static website with HTML, CSS, and JavaScript

Variables

  analytics    Include analytics. Defaults to false.
  author       Author name
  title        Website title

Usage

  seed <PROJECT> -t web [-D KEY=VALUE]...

  Use KEY=VALUE for strings and KEY:=JSON for JSON values.
```

### `seed -lg`

```text
Git profiles

  github    GitHub, private
  local     Local repository
  ssh       SSH (default)

Usage

  seed <PROJECT> -t <TYPE> --git [PROFILE]
```

## Implementation note

The config parser in [src/core/git.rs](../src/core/git.rs) currently rejects unknown top-level
fields. Update it to accept the optional `types` table so the new documentation can coexist with
existing Git profiles. Keep Git configuration and subprocesses out of ordinary scaffolding runs
without `--git`.
