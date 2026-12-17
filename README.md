# seed

`seed` is a lightweight CLI for scaffolding new projects from your own templates. Save the files
you reuse in `~/.seed/` and choose a template by name when you start a project.

## Install

Install from GitHub with Cargo.

```sh
cargo install --git https://github.com/hughbien/seed.git
```

For local development, run this from the repository root.

```sh
cargo install --path .
```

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
the template name must be single directory names.

### Options

| Short | Long | Description |
|-------|------|-------------|
| `-t <TYPE>` | `--type <TYPE>` | Select the template in `~/.seed/<TYPE>/`. Required. |
| `-D <ARG>` | `--data <ARG>` | Pass `KEY=VALUE` or `KEY:=JSON`. Repeat for each key. |
| `-h` | `--help` | Show usage and options. |
| `-V` | `--version` | Print the version. |

### Project creation

- `seed` includes dotfiles, binary files, empty directories, and files listed in `.gitignore`.
  It runs no scripts or Git commands. On Unix, file permissions respect your umask.
- The destination must be new and outside the selected template. An existing file, directory,
  or symlink at the destination stops the copy, even if the directory is empty.
- `seed` checks the template and renders all `.j2` files before creating the project. It rejects
  symbolic links, special files, and conflicting outputs such as `Cargo.toml` and `Cargo.toml.j2`
  in the same directory. Keep the template unchanged during the run.
- If a write fails after the project directory is created, `seed` leaves the partial project in
  place. Inspect it before choosing a new destination or moving it aside to retry.

Errors go to stderr. Exit status is `0` for success, `1` for a template or filesystem error,
and `2` for invalid arguments.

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

## Development

Run these commands from the repository root with Rust, Cargo, rustfmt, and Clippy installed.

| Command | Action |
|---------|--------|
| `make build` | Build the debug binary in `target/debug/`. |
| `make run` | Run the CLI. Pass flags with `make run ARGS=--help`. |
| `make test` | Run tests for both crates and the CLI integration tests. |
| `make lint` | Check formatting and treat Clippy warnings as errors. |
| `make fmt` | Format the Rust source and tests. |
| `make check` | Run lint checks and tests. |
| `make clean` | Remove build artifacts. |

### TODO

- [x] Copy ordinary files and directories with `seed hello --type cli`.
- [x] Render `.j2` files with MiniJinja.
- [x] Pass command-line arguments to templates with `-D` or `--data`.
- [ ] Initialize a Git repository with `git`.
- [ ] Configure Git with `git=public`, `git=private`, or `git=custom`.

## Architecture

`seed` uses a functional core and an imperative shell. One Cargo package builds two crates.

1. The `seed` binary collects arguments with clap. The `seed_core` library validates the names
   and parses `--data` assignments into `TemplateVars` before the binary looks up the template.
2. The binary scans the template. The library builds a `ProjectPlan` with validated source and
   output paths, ordering directories before their contents.
3. The binary reads each `.j2` file and passes its text to the core renderer. All files share
   one rendering context with the project name, template name, and user variables.
4. The binary holds rendered output in memory until all templates succeed. It then creates the
   project, writes the rendered files, and streams ordinary files from the template directory.

`make lint` checks the core against the list of restricted APIs in [clippy.toml](clippy.toml).
These checks catch common side effects, but they cannot prove that every function is pure.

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
│   │   ├── names.rs      # Project and template names
│   │   ├── plan.rs       # Source and output validation
│   │   ├── render.rs     # MiniJinja context and rendering
│   │   └── variables.rs  # String and JSON assignments
│   └── shell/
│       ├── main.rs       # CLI and orchestration
│       ├── scan.rs       # Template inventory
│       └── copy.rs       # Project creation
└── tests/
    ├── common/           # Isolated test directories
    ├── cli.rs            # Arguments, help, and version
    ├── copy.rs           # Filesystem behavior
    └── render.rs         # Rendered files and failures
```
