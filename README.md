# Seed

`seed` is a lightweight CLI for scaffolding new projects from your own templates. Save the files
you reuse in `~/.seed/` and choose a template by name when you start a project.

## Install

Install from GitHub:

```sh
git clone https://github.com/hughbien/seed
cd seed
cargo build --release
cp target/release/seed path/to/bin/.
```

### Tab completion

With `seed` on your `PATH`, run the following line in Bash. Add it to `~/.bashrc` or
`~/.bash_profile` to enable completion in new shells.

```bash
eval "$(SEED_COMPLETE=bash seed)"
```

In Zsh, add `source <(SEED_COMPLETE=zsh seed)` to `~/.zshrc` after `compinit`.

After `seed hello --type` or `seed -l` and a space, Tab completes a directory name from `~/.seed/`.
After `--git` and a space, Tab completes profile names from `git.profiles` in `~/.seed/config.toml`.
Both short flags (`-t` and `-g`) work too. Seed reads the current names each time you press Tab.

## Usage

Put your starter files in `~/.seed/cli/`. From the directory where you want your new project, run
the following command.

```sh
seed hello_world --type cli
```

`seed` creates `./hello_world/` from `~/.seed/cli/`. It renders files ending in `.j2` with
MiniJinja and copies every other file byte for byte. The original template stays in place.
The command exits silently on success.

The shorter command `seed hello_world -t cli` does the same thing. Both the project name and
the template name must be single directory names. To initialize a repository, configure a
[Git profile](#git-profiles) and run `seed hello_world -t cli --git local`.

### Options

| Short | Long | Description |
|-------|------|-------------|
| `-t <TYPE>` | `--type <TYPE>` | Select the template in `~/.seed/<TYPE>/`. Required for project creation. |
| `-D <ARG>` | `--data <ARG>` | Pass `KEY=VALUE` or `KEY:=JSON`. Repeat for each key. |
| `-g [PROFILE]` | `--git [PROFILE]` | Initialize Git using the named profile or `git.default`. |
| `-l` | `--list` | List project types, describe a type, or list Git profiles. |
| `-h` | `--help` | Show usage and options. |
| `-V` | `--version` | Print the version. |

### List templates and profiles

| Command | Short form | Output |
|---------|------------|--------|
| `seed --list` | `seed -l` | Template directories in `~/.seed/` and their descriptions. |
| `seed --list cli` | `seed -l cli` | The `cli` description, documented variables, and usage. |
| `seed --list --git` | `seed -lg` | Git profile names and descriptions, with the default marked. |

Listing creates no files and runs no Git commands. Pass the template name directly after
`--list`. Keep `--type` and `--data` for project creation.

### Project creation

- `seed` includes dotfiles, binary files, empty directories, and files listed in `.gitignore`.
  Without `--git`, it skips Git commands and configuration. On Unix, permissions respect your umask.
- The destination must be new and outside the selected template. An existing file, directory,
  or symlink at the destination stops the copy, even if the directory is empty.
- `seed` checks the template and renders all `.j2` files before creating the project. It rejects
  symbolic links, special files, and conflicting outputs such as `Cargo.toml` and `Cargo.toml.j2`
  in the same directory. Keep the template unchanged during the run.
- Without `--git`, a write error can leave a partial project. With `--git`, `seed` prepares the
  project in a temporary directory and moves it into place only after Git setup succeeds.

Errors go to stderr. Exit status is `0` for success, `1` for configuration, template, filesystem,
or Git failures, and `2` for invalid arguments, including an unknown profile name.

## Configure

### Templates

To add a template, create a directory under `~/.seed/` and put your starter files inside. The
directory name is the value you pass to `--type`.

For example, you could keep a Rust command-line template in `cli/` and a static site template in
`web/`.

```text
~/.seed/
├── cli/
│   ├── .gitignore
│   ├── Cargo.toml.j2
│   ├── README.md.j2
│   └── src/
│       └── main.rs
└── web/
    ├── index.html
    └── style.css
```

The example command creates this project.

```text
hello_world/
├── .gitignore
├── Cargo.toml
├── README.md
└── src/
    └── main.rs
```

To create a project from the website template, run `seed homepage --type web`.

### Document a template

Add optional descriptions to `~/.seed/config.toml` alongside any [Git profiles](#git-profiles).
For example, to document `~/.seed/cli/` and its `vars.name` variable, add these tables.

```toml
[types.cli]
description = "Rust CLI with a functional core and imperative shell"

[types.cli.vars]
name = "Default name to greet. Defaults to World."
```

Run `seed -l cli` to read the description and variable help. Seed omits the Variables section
when no variables are documented. To use the variable, run `seed hello -t cli -D name=Ada`.

`seed -l` lists directories even without a config file and ignores entries for missing
directories. The descriptions are for reference only. You can pass undocumented variables,
and any defaults mentioned here still need to be set in the template.

### Rendering with MiniJinja

`seed` renders UTF-8 files with the exact suffix `.j2` using
[MiniJinja](https://docs.rs/minijinja/latest/minijinja/syntax/). It strips the suffix once
and leaves directory names unchanged. For example, `docs/README.md.j2` becomes `docs/README.md`.

Use `{{ project }}` for the new project name and `{{ template }}` for the selected template name.
With `seed hello_world -t cli`, they expand to `hello_world` and `cli`. Save the following as
`~/.seed/cli/Cargo.toml.j2` to generate a manifest with `name = "hello_world"`.

```toml
[package]
name = "{{ project }}"
version = "0.1.0"
edition = "2024"
```

If you previously copied `.j2` files verbatim, those files now render automatically. To generate
a file named `example.j2`, name its template `example.j2.j2`. Wrap literal Jinja syntax inside
`{% raw %}` and `{% endraw %}`. Rendering preserves trailing newlines and uses plain text
without HTML escaping. Invalid UTF-8, syntax errors, and undefined variables stop generation.

### Passing data to templates

Use `-D` or `--data` once per key. Use `=` for a string and `:=` for JSON. For example,
`tests=false` supplies the nonempty string `"false"`, which is true in a conditional.
`tests:=false` supplies the boolean `false`. In Bash or Zsh, single-quote assignments that
contain spaces or JSON to preserve the quotes and pass each assignment as one argument.

```sh
seed hello_world -t cli \
  -D 'author=Hugh Bien' \
  --data 'features:=["async","logging"]' \
  -D 'tests:=false' \
  -D 'database:={"host":"localhost","port":5432}'
```

Access the values under `vars`. For example, save this as `~/.seed/cli/README.md.j2` before
running the command above.

```jinja
# {{ project }}
Generated from {{ template }} by {{ vars.author }}.
Features: {{ vars.features | join(", ") }}
Tests: {{ "enabled" if vars.tests else "disabled" }}
Database: {{ vars.database.host }}:{{ vars.database.port }}
```

The generated `hello_world/README.md` contains the following text.

```markdown
# hello_world
Generated from cli by Hugh Bien.
Features: async, logging
Tests: disabled
Database: localhost:5432
```

- Keys are case-sensitive and must match `[A-Za-z_][A-Za-z0-9_]*`. Each key can appear only
  once. Use a JSON array for a list and a JSON object for nested fields.
- `key=` supplies an empty string. String values keep any additional `=` signs and literal
  template syntax. JSON values can also be numbers or `null`.
- `-D project=demo` sets `{{ vars.project }}`. The built-ins `{{ project }}` and `{{ template }}`
  always refer to the project and template names.
- Give optional values a fallback, such as `{{ vars.license | default("MIT") }}`.

### Git profiles

Git setup requires Git on macOS or Linux and a filesystem that supports exclusive directory
renames. Put profiles in `~/.seed/config.toml`. For local use alone, you can keep just the
`[git.profiles.local]` table and run `seed hello -t cli --git local`.

```toml
[git]
default = "ssh"

[git.profiles.local]
type = "local"

[git.profiles.ssh]
type = "ssh"
description = "Personal projects"
url = "git.example.com:git/{{ project }}"

[git.profiles.private]
type = "github"

[git.profiles.public]
type = "github"
visibility = "public"

[git.profiles.work]
type = "github"
owner = "example-org"
visibility = "internal"
```

Set `description` on any profile to customize its entry in `seed -lg`. If the description is
missing or blank, Seed shows the provider and, for GitHub, the repository visibility. The
default profile always gets the `(default)` marker.

Omit `--git` to skip Git entirely. Bare `--git` requires `git.default`. An explicit name selects
that profile directly. Names are case-sensitive. Put the project before `--git` so the parser
can distinguish the project from the optional profile.

| Command | Value of `git` in templates | Result with the example config |
|---------|----------------------------|--------------------------------|
| `seed hello -t cli` | `none` | Files only |
| `seed hello -t cli --git` | `"ssh"` | Same as `--git ssh` |
| `seed hello -t cli --git local` | `"local"` | Local repository without a remote |
| `seed hello -t cli --git private` | `"private"` | Private GitHub repository |
| `seed hello -t cli --git=work` | `"work"` | Internal repository in `example-org` |

**Generated files stay local and unstaged for review.** Local and SSH repositories start
with no commits. GitHub receives one empty commit, including your Git author name and email.

- **Local** runs `git init` in the staged project.
- **SSH** requires `ssh`, `scp`, a known host key, and noninteractive access to a trusted
  server with Git. Replace the example host and create the parent directory there first.
  Use `[user@]host:path` with one `{{ project }}` or `{{project}}` in the home-relative path.
  Use letters A-Z and a-z, digits, dots, underscores and hyphens in each component. Avoid
  leading hyphens, `.` and `..`. `seed` reserves a new directory, uploads an empty bare
  repository, then clones it and checks that it is empty before writing any files.
- **GitHub** requires a configured Git identity and an authenticated
  [GitHub CLI](https://cli.github.com/manual/gh_repo_create). The owner defaults to the active
  account. Visibility defaults to `private`. Use `public` to make the repository public or
  `internal` with an eligible organization as `owner`. After verifying the initial push, `seed`
  uses `gh api graphql` to disable the wiki, issues, sponsorships, discussions, projects, and
  pull requests. GitHub's "Preserve this repository" setting stays at its default.

Both remote types set `origin`. All profiles skip Git's template files and disable hooks for
setup commands. Git mode reserves `.git` in project names and output paths. You can include
`.gitignore` files as usual.

If remote setup fails, `seed` leaves the local destination untouched. It never reuses or
deletes an existing remote. If a remote was created before a later failure or the connection
dropped during creation, inspect the reported remote before retrying.

### Using `git` in templates

`{{ git }}` exposes the selected profile name. It is always defined and is `none` when Git is
disabled. Use `{{ git or "" }}` for blank output in that case. Passing `-D git=example` sets
only `{{ vars.git }}` and has no effect on repository creation.

```jinja
{% if git is none %}
Git disabled
{% elif git == "private" %}
Private profile
{% else %}
Git profile: {{ git }}
{% endif %}
```

## Development

The compiled `seed` binary has no runtime dependencies to install for basic scaffolding.
The optional `--git` flag requires Git. See [Git profiles](#git-profiles) for the tools each
profile needs.

### Development dependencies

- Rust and Cargo to build and test `seed`.
- `rustfmt` and Clippy to format and lint Rust code.
- `make` to run the targets below.
- `rumdl` on your `PATH` for `make md-fmt` and `make md-lint` only.
- Git for integration tests, which use temporary local repositories and stand-ins for `ssh`,
  `scp`, and `gh`.
- Bash for the completion test on Unix.

Cargo fetches the library dependencies.

### Make targets

Run these commands from the repository root.

| Command | Action |
|---------|--------|
| `make build` | Build the debug binary in `target/debug/`. |
| `make release` | Build the optimized binary at `target/release/seed`. |
| `make install` | Build and copy the release binary to `$INSTALL_DIR/seed`. |
| `make run` | Run the CLI. Pass flags with `make run ARGS=--help`. |
| `make test` | Run tests for both crates and the CLI integration tests. |
| `make check` | Run `cargo check --all-targets` by default. |
| `make lint` | Check Rust formatting and treat Clippy warnings as errors. |
| `make fmt` | Format the Rust source and tests. |
| `make md-lint` | Run `rumdl check` to report Markdown issues without editing files. |
| `make md-fmt` | Run `rumdl check --fix` to fix Markdown issues in place. |
| `make verify` | Run `make lint` and `make test` for the entire project. |
| `make clean` | Remove build artifacts. |

Use `ARGS` to narrow the scope of `run`, `test`, `check`, `lint`, `fmt`, `md-lint`, and `md-fmt`.

## Architecture

One Cargo package builds two crates. Dependencies run in one direction, from shell to core.

- The [`seed` binary](src/shell/main.rs) is the imperative shell. It collects arguments with
  clap, reads the environment and config, handles files, runs commands, and reports errors.
- The [`seed_core` library](src/core/lib.rs) is the functional core. It validates names and
  variables, resolves Git profiles, plans the output tree, and renders MiniJinja templates.

`make lint` checks the core against the restricted APIs in [clippy.toml](clippy.toml). Clippy
catches common side effects, but it cannot prove that every function is pure.

### How seed creates a project

For `seed hello_world -t cli` with or without `--git`, the shell
[scans the template](src/shell/scan.rs) and passes relative paths to the
[planner](src/core/plan.rs). The planner checks for conflicting outputs and orders directories
before their contents.

```mermaid
sequenceDiagram
    participant Core as seed_core (library)
    participant Shell as seed (binary)
    participant FS as Filesystem
    participant Git as Git tools

    Shell->>Core: Validate names and parse --data
    Core-->>Shell: Typed names and TemplateVars
    opt Git requested
        Shell->>FS: Read config
        Shell->>Core: Resolve profile for hello_world
        Core-->>Shell: Profile name and GitPlan
        Shell->>FS: Check destination
    end
    Shell->>FS: Scan ~/.seed/cli/
    FS-->>Shell: File and directory entries
    Shell->>Core: Plan outputs from names and entries
    Core-->>Shell: ProjectPlan
    Shell->>Core: Build context with variables and profile name
    Core-->>Shell: TemplateContext

    loop Each .j2 file
        Shell->>FS: Read template
        FS-->>Shell: UTF-8 text and permissions
        Shell->>Core: Render text with the shared context
        Core-->>Shell: Rendered text
    end

    Note over Shell,FS: All templates rendered successfully
    alt Git requested
        Shell->>FS: Create private staging directory
        Shell->>Git: Initialize locally or create and clone SSH remote
        Shell->>Git: Check for an empty working repository
        opt GitHub profile
            Shell->>Git: Create and verify empty initial commit
        end
    else Git disabled
        Shell->>FS: Create hello_world/
    end
    loop Each action in plan order
        alt CreateDirectory
            Shell->>FS: Create subdirectory
        else CopyFile
            Shell->>FS: Stream original bytes
        else RenderFile
            Shell->>FS: Write buffered text
        end
    end
    opt Git requested
        alt GitHub profile
            Shell->>Git: Create remote, push empty commit, verify refs
            Shell->>Git: Disable repository features with gh
        else SSH profile
            Shell->>Git: Recheck remote for unexpected refs
        end
        Shell->>FS: Move into hello_world/ only if absent
    end
```

The shell [prepares all rendered files in memory](src/shell/copy.rs) using one
[MiniJinja context](src/core/render.rs) with `project`, `template`, `git`, and `vars`.
For Git runs, [staging](src/shell/stage.rs) keeps the destination free until the final move.
The move fails if another process has claimed the name in the meantime.

### Project structure

```text
seed/
├── Cargo.toml
├── Cargo.lock
├── clippy.toml
├── Makefile
├── src/
│   ├── core/
│   │   ├── lib.rs        # Library API and lint rules
│   │   ├── git.rs        # Git profile selection and validation
│   │   ├── names.rs      # Project and template names
│   │   ├── plan.rs       # Source and output validation
│   │   ├── render.rs     # MiniJinja context and rendering
│   │   └── variables.rs  # String and JSON assignments
│   └── shell/
│       ├── main.rs       # CLI and orchestration
│       ├── git.rs        # Git commands and local setup
│       ├── git/          # SSH and GitHub providers
│       ├── stage.rs      # Temporary worktree and exclusive move
│       ├── scan.rs       # Template inventory
│       └── copy.rs       # Project creation
└── tests/
    ├── common/           # Isolated test directories
    ├── fixtures/         # Offline stand-ins for remote tools
    ├── cli.rs            # Arguments, help, and version
    ├── copy.rs           # Filesystem behavior
    ├── git.rs            # Git profiles, remotes, and failure recovery
    └── render.rs         # Rendered files and failures
```
