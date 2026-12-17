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

Run `seed` to print `Hello World` to standard output. Use `seed --help` to see the available options.

### Planned scaffolding

Project generation and template configuration are still in development.

```sh
seed hello_world --type cli
```

This command would create `./hello_world/` from the files in `~/.seed/cli/`.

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
│   ├── Cargo.toml
│   └── src/
│       └── main.rs
└── web/
    ├── index.html
    └── style.css
```

The `hello_world` project would keep the directory structure of the `cli` template.

```text
hello_world/
├── .gitignore
├── Cargo.toml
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
| `make test` | Run the CLI integration tests. |
| `make lint` | Check formatting and treat Clippy warnings as errors. |
| `make fmt` | Format the Rust source and tests. |
| `make check` | Run lint checks and tests. |
| `make clean` | Remove build artifacts. |

## Architecture

### Project structure

```text
seed/
├── Cargo.toml
├── Cargo.lock
├── Makefile
├── src/
│   └── main.rs    # CLI entry point and clap argument parser
└── tests/
    └── cli.rs     # Integration tests for the compiled binary
```
