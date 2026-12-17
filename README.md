# seed

`seed` is a lightweight CLI for scaffolding new projects from your own templates. Save the files
you reuse in `~/.seed/` and choose a template by name when you start a project.

## Install

From GitHub:

```sh
cargo install --git https://github.com/hughbien/seed.git
```

For local development:

```sh
cargo install --path .
```

## Usage

Run `seed` to print `Hello World` to standard output. Use `seed --help` to list the options.

### Planned scaffolding

Project generation and template rendering are still in development. The examples below show
the planned workflow.

```sh
seed hello_world --type cli
```

This command would create `./hello_world/` from the files in `~/.seed/cli/` and set the template
variable `project_name` to `hello_world`.

## Configure

### Planned templates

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

### Rendering with MiniJinja

Add `.j2` to a filename to opt into [MiniJinja](https://docs.rs/minijinja/latest/minijinja/syntax/)
rendering. `seed` will remove the suffix from the generated filename and copy all other files
byte for byte. This lets you include images and source files that use their own template syntax.

For example, put the following in `~/.seed/cli/Cargo.toml.j2`.

```toml
[package]
name = "{{ project_name }}"
version = "0.1.0"
edition = "2024"
```

With `seed hello_world --type cli`, the generated `Cargo.toml` would contain `name = "hello_world"`.
MiniJinja's strict mode will report an error if a template tries to print an undefined variable.

```text
hello_world/
├── .gitignore
├── Cargo.toml
├── README.md
└── src/
    └── main.rs
```

The command `seed homepage --type web` would use the website template.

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

- `seed hello --type cli` copies over directory without any rendering/processing
- `seed hello --type cli` renders with Jinja
- passing in arguments to templates
- each type gets its own configuration, passed in as arguments to templates
- git initialization via `git`
- git configuration via `git=public`, `git=private`, or `git=custom`
- before/after hooks

## Architecture

`seed` uses a functional core and an imperative shell. One Cargo package builds two crates.

- The `seed_core` library returns the greeting as a string without printing it.
- The `seed` binary parses arguments with clap, calls the library, and writes the result to stdout.

The binary can call the library's public API. The library cannot import the binary. Both crates
share dependencies, so keep CLI parsing and I/O in the shell.

For scaffolding, the shell will read the template files and write the generated project. The core
will render templates in memory with MiniJinja using the text and variables supplied by the shell.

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
│   │   └── lib.rs    # Pure functions
│   └── shell/
│       └── main.rs   # CLI entry point and I/O
└── tests/
    └── cli.rs        # Integration tests for the compiled binary
```
