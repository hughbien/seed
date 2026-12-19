# Seed

## Functional core and imperative shell

- Keep `src/core/` deterministic. Pass in all inputs and return values or errors. Avoid shared
  mutable state and callbacks that perform I/O.
- Keep clap, filesystem access, environment variables, clocks, and terminal I/O in `src/shell/`.
  For scaffolding, let core decide which files to create and let shell write them.
- Call the public `seed_core` API from the `seed` binary. Keep both crates in one Cargo package.
- Parse project and template names with the types in `src/core/names.rs`. Collect raw `--data`
  arguments with clap and validate them in `src/core/variables.rs` before template lookup.
  Keep user values under `vars` and separate from the filesystem plan.
- Collect relative paths in `src/shell/scan.rs`, then validate and order them in `src/core/plan.rs`.
  Pass the validated `ProjectPlan` and `TemplateVars` to `src/shell/copy.rs`. Preserve the refusal
  to overwrite existing destinations.
- Keep `.j2` output naming and collision checks in the plan. Render supplied text in
  `src/core/render.rs` without a filesystem loader. Finish all rendering in memory before the
  shell creates the project directory. Stream ordinary files unchanged.
- Skip Git configuration and subprocesses when `--git` is absent. Resolve a bare flag through
  `git.default` and an explicit name through `git.profiles` in `src/core/git.rs`. Pass only the
  resolved name or `None` to the renderer as `git`. Keep `vars.git` independent.
- For Git runs, validate output paths against `.git`, then use `src/shell/stage.rs` to publish
  the prepared working tree with an exclusive rename. Never replace a competing destination
  or clean up a remote on failure.
- Keep Git subprocesses in `src/shell/git.rs` and its provider modules. Verify SSH clones are
  empty before writing files. GitHub pushes one empty initial commit. Never stage generated
  files or persist changes to the user's Git settings.
- Enforce the restrictions in `clippy.toml` from `src/core/lib.rs`. The package-level allowances in
  `Cargo.toml` let the shell and integration tests use those APIs.

## Verification

- Run `make verify` from the repository root to check formatting, lint both crates, and run tests.
- Test pure logic in core. Check arguments and exit codes in `tests/cli.rs`, copying in
  `tests/copy.rs`, and rendering in `tests/render.rs`. Use `tests/common` to set home and cwd on
  each child process so tests leave the user's templates untouched.
- Run `cargo test --test git` for profile and repository behavior. Use real Git in temporary
  directories with `tests/fixtures/` standing in for `ssh`, `scp`, and `gh`. Keep tests offline.
