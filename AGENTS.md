# seed

## Functional core and imperative shell

- Keep `src/core/` deterministic. Pass in all inputs and return values or errors. Avoid shared
  mutable state and callbacks that perform I/O.
- Keep clap, filesystem access, environment variables, clocks, and terminal I/O in `src/shell/`.
  For scaffolding, let core decide which files to create and let shell write them.
- Call the public `seed_core` API from the `seed` binary. Keep both crates in one Cargo package.
- Enforce the restrictions in `clippy.toml` from `src/core/lib.rs`. The package-level allowances in
  `Cargo.toml` let the shell and integration tests use those APIs.

## Verification

- Run `make check` from the repository root to check formatting, lint both crates, and run tests.
- Test pure logic in core. Test stdout, stderr, and exit codes in `tests/cli.rs`.
