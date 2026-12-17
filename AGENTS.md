# seed

## Functional core and imperative shell

- Keep `src/core/` deterministic. Pass in all inputs and return values or errors. Avoid shared
  mutable state and callbacks that perform I/O.
- Keep clap, filesystem access, environment variables, clocks, and terminal I/O in `src/shell/`.
  For scaffolding, let core decide which files to create and let shell write them.
- Call the public `seed_core` API from the `seed` binary. Keep both crates in one Cargo package.
- Parse project and template names with the types in `src/core/names.rs`. Collect relative paths
  in `src/shell/scan.rs`, then validate and order them in `src/core/plan.rs`. Pass only a validated
  `ProjectPlan` to `src/shell/copy.rs`. Preserve the refusal to overwrite existing destinations.
- Enforce the restrictions in `clippy.toml` from `src/core/lib.rs`. The package-level allowances in
  `Cargo.toml` let the shell and integration tests use those APIs.

## Verification

- Run `make check` from the repository root to check formatting, lint both crates, and run tests.
- Test pure logic in core. Check arguments and exit codes in `tests/cli.rs` and filesystem
  behavior in `tests/copy.rs`. Use `tests/common` to set the home and working directories on
  each child process so tests leave the user's templates untouched.
