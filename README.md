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

`seed` creates `./hello_world/` and copies the contents of `~/.seed/cli/` directly into it.
The original template stays in place. A successful copy exits silently.

The shorter command `seed hello_world -t cli` does the same thing. Both the project name and
the template name must be single directory names.

### Options

| Short | Long | Description |
|-------|------|-------------|
| `-t <TYPE>` | `--type <TYPE>` | Copy the template from `~/.seed/<TYPE>/`. Required for copying. |
| `-h` | `--help` | Show usage and options. |
| `-V` | `--version` | Print the version. |

### Copy behavior

- Files keep their names and contents, including dotfiles, binary files, and `.j2` files.
  Empty directories are preserved. On Unix, file permissions respect your umask.
- `seed` copies all regular files, including files listed in `.gitignore`. It runs no scripts
  or Git commands.
- The destination must be new and outside the selected template. An existing file, directory,
  or symlink at the destination stops the copy, even if the directory is empty.
- `seed` checks the template before creating the project. It rejects symbolic links and special
  files such as sockets or named pipes. Keep the template unchanged while copying.
- If a copy fails after the project directory is created, `seed` leaves the partial project in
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
├── Cargo.toml.j2
├── README.md.j2
└── src/
    └── main.rs
```

To create a project from the website template, run `seed homepage --type web`.

### Planned rendering with MiniJinja

Rendering is planned for a later release. Today, `seed` copies a file named `Cargo.toml.j2`
with its suffix and any expressions like `{{ project_name }}` intact.

The planned [MiniJinja](https://docs.rs/minijinja/latest/minijinja/syntax/) integration will
render files ending in `.j2` and remove that suffix. For example, given this `Cargo.toml.j2`,
`seed hello_world --type cli` would generate a `Cargo.toml` containing `name = "hello_world"`.

```toml
[package]
name = "{{ project_name }}"
version = "0.1.0"
edition = "2024"
```

Strict mode will report an error if a template tries to print an undefined variable.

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

- [x] Copy a template directory verbatim with `seed hello --type cli`.
- [ ] Render `.j2` files with MiniJinja.
- [ ] Pass command-line arguments to templates.
- [ ] Supply per-type configuration as template arguments.
- [ ] Initialize a Git repository with `git`.
- [ ] Configure Git with `git=public`, `git=private`, or `git=custom`.
- [ ] Run before and after hooks.

## Architecture

`seed` uses a functional core and an imperative shell. One Cargo package builds two crates.

1. The `seed` binary parses arguments with clap and scans the template for files and directories.
2. The `seed_core` library validates the names and relative paths. It builds a `ProjectPlan` with
   the template name, project name, and entries ordered so parents precede their children.
3. The binary executes the plan. It creates each directory and streams each file into a new file.
   File contents stay out of the plan.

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
│   │   ├── lib.rs      # Library API and lint rules
│   │   ├── names.rs    # Project and template names
│   │   └── plan.rs     # Entry validation and ordering
│   └── shell/
│       ├── main.rs     # CLI and orchestration
│       ├── scan.rs     # Template inventory
│       └── copy.rs     # Project creation
└── tests/
    ├── common/         # Isolated test directories
    ├── cli.rs          # Arguments, help, and version
    └── copy.rs         # Filesystem behavior
```
