# Render MiniJinja templates and pass CLI arguments

Implement [README TODOs 2 and 3](../README.md#todo) in two steps. First, make `.j2` files
render with the project and template names. Then add repeatable `-D` and `--data` options for
user variables. Each step should work on its own and pass `make check`.

Keep per-type configuration, Git, hooks, and expressions in filenames out of this change.

## Example and acceptance criteria

With no additional arguments, `seed hello_world -t cli` should turn `Cargo.toml.j2` containing
`name = "{{ project }}"` into `hello_world/Cargo.toml` containing `name = "hello_world"`.
The template under `~/.seed/cli/` stays unchanged.

Once both steps are complete, a template author can also use typed variables.

```sh
seed hello_world -t cli \
  -D 'author=Hugh Bien' \
  --data 'features:=["async","logging"]' \
  -D 'tests:=false' \
  -D 'database:={"host":"localhost","port":5432}'
```

Use this template in `~/.seed/cli/README.md.j2`.

```jinja
# {{ project }}
Generated from {{ template }} by {{ vars.author }}.
Features: {{ vars.features | join(", ") }}
Tests: {{ "enabled" if vars.tests else "disabled" }}
Database: {{ vars.database.host }}:{{ vars.database.port }}
```

The command should produce the following `hello_world/README.md`.

```markdown
# hello_world
Generated from cli by Hugh Bien.
Features: async, logging
Tests: disabled
Database: localhost:5432
```

## Step 1. Render files with built-in variables

### Plan the output tree in core

Keep [scan.rs](../src/shell/scan.rs) responsible for inspecting the source tree. It should still
return `Vec<Entry>` with relative paths. Extend [plan.rs](../src/core/plan.rs) to distinguish
the scanned entries from the actions the shell will execute.

```rust
pub enum Action {
    CreateDirectory(PathBuf),
    CopyFile(PathBuf),
    RenderFile { source: PathBuf, destination: PathBuf },
}
```

Keep `ProjectPlan::try_new`, both typed names, and the existing source validation. Expose
validated actions in parent-first order through `ProjectPlan::actions()`. Keep the existing
`entries()` accessor for callers inspecting the input. Re-export the new public types from
[lib.rs](../src/core/lib.rs).

| Relative source | Action | Relative output |
|---|---|---|
| `src/main.rs` | Copy bytes | `src/main.rs` |
| `assets/logo.png` | Copy bytes | `assets/logo.png` |
| `.gitignore.j2` | Render UTF-8 | `.gitignore` |
| `docs/README.md.j2` | Render UTF-8 | `docs/README.md` |
| `example.j2.j2` | Render once | `example.j2` |
| `assets.j2/` | Create directory | `assets.j2/` |

- Classify regular files by the exact, case-sensitive final suffix `.j2`. Strip it once from
  the last component only. Keep paths as `PathBuf` and use native filename operations so that
  non-UTF-8 paths survive. Use lossy conversion only for diagnostics.
- Validate the stripped filename before joining it to its parent. Reject empty names, `.`,
  and `..` from inputs such as `.j2`, `..j2`, and `...j2`. Recheck the resulting relative path.
- Index output paths by destination. Reject duplicate targets and file/directory conflicts,
  identifying both sources. For example, `Cargo.toml` and `Cargo.toml.j2` cannot coexist in the
  same template directory. Keep exclusive file creation for filesystem-specific collisions.

### Render in memory in core

Add `src/core/render.rs`. Build one MiniJinja environment and one `TemplateContext` per invocation.
Expose the validated project name as `{{ project }}` and the selected template name as
`{{ template }}`. Both are strings. Start with an empty `vars` map and populate it from the CLI
in step 2.

- Use MiniJinja 3's `render_named_str` with the relative source name, UTF-8 text, and context.
  Return a string or a render error. Keep path lookup, file reads, and writes in the shell.
- Set `UndefinedBehavior::Strict` so missing values fail. Allow intentional fallbacks such as
  `{{ vars.license | default("MIT") }}`. Use `AutoEscape::None` for source text. Preserve final
  newlines with `env.set_syntax(SyntaxConfig::builder().keep_trailing_newline(true).build()?)`.
- Treat values as data. Never evaluate a value as a second template. Keep rendering independent
  of the filesystem and environment. Leave cross-file includes and loaders for a later decision.

### Prepare before writing in the shell

1. In [main.rs](../src/shell/main.rs), retain the current name parsing, template lookup, scan,
   and plan construction. Update the help text to explain copying and rendering.
2. In [copy.rs](../src/shell/copy.rs), prepare every render action before creating the project
   root. Read each template as UTF-8, call the core renderer, and retain the rendered bytes
   and source permissions for the write phase. Keep ordinary files on the existing streaming
   path. Memory use grows with the rendered output, so avoid keeping the input text as well.
3. Only after all renders succeed, create the new root with `fs::create_dir`. Factor the existing
   exclusive open and Unix mode handling into a shared helper. Use `io::copy` for ordinary files
   and `write_all` for rendered bytes. Both paths must honor the umask and refuse overwrites.
4. Report invalid UTF-8, syntax errors, and undefined variables on stderr with the relative
   source path, line when available, and cause. Avoid dumping the context. These failures must
   leave the destination absent. Preserve the existing incomplete-project warning for failures
   after creation. Never delete an existing destination during error recovery.

## Step 2. Accept template arguments

Add `serde_json = "1"` and enable MiniJinja's `serde` feature in [Cargo.toml](../Cargo.toml).
Update `Cargo.lock`. The current MiniJinja 3.1 dependency does not enable that feature by default.
Use the existing clap parser and test dependencies.

### Parse and validate in core

Add `src/core/variables.rs` with a `TemplateArgument` parsed by `FromStr` and a `TemplateVars`
wrapper around `BTreeMap<String, serde_json::Value>`. Build the map in argument order.
Keep the map private so duplicate checks happen before insertion.

| CLI argument | Value available to MiniJinja |
|---|---|
| `-D version=1.0` | String `"1.0"` |
| `-D enabled=false` | String `"false"` |
| `-D 'enabled:=false'` | Boolean `false` |
| `-D 'port:=8080'` | Number `8080` |
| `-D 'features:=["a","b"]'` | Array, iterable with `{% for item in vars.features %}` |
| `-D 'db:={"host":"localhost"}'` | Object accessible as `vars.db.host` |
| `-D 'owner:=null'` | Explicit JSON null, distinct from a missing key |

- Split on the first `=` only. A trailing `:` on the left selects JSON parsing with
  `serde_json::from_str`. Otherwise preserve the entire right side, including spaces and any
  further `=` or `:=`. Accept `key=` as an empty string and reject `key:=` as invalid JSON.
- Require case-sensitive keys matching `[A-Za-z_][A-Za-z0-9_]*`. Reject bare keys, empty keys,
  dotted keys, malformed JSON, and duplicate keys across both flags and assignment forms.
  One JSON array supplies multiple values for a single key.
- Keep user data under `vars`. For example, `seed hello_world -t cli --data project=demo`
  exposes `hello_world` as `{{ project }}` and `demo` as `{{ vars.project }}`. The same rule
  applies to `{{ template }}` and `{{ vars.template }}`. Pass the map through
  `minijinja::value::Serde(&map)` in the `context!` macro so nested JSON keeps its types.

### Wire the CLI to the renderer

In `src/shell/main.rs`, collect repeatable arguments in a `Vec<String>` using
`#[arg(short = 'D', long = "data", value_name = "KEY=VALUE|KEY:=JSON")]`. Each occurrence
consumes one argument. Leave comma splitting off. Parse the full list in core before template
lookup. Map invalid data to clap's `ValueValidation` error path with a short explanation
and the offending key where available. Pass the validated variables to the renderer once for
all files. Keep template arguments out of the filesystem plan.

Preserve silent success (0), template and filesystem errors (1), and CLI usage errors (2).
Help and version must still work without a home directory or a template.

## Tests and completion

- **Core.** Test action ordering, suffix edge cases, output collisions, both built-ins, strict
  undefined values, explicit defaults, trailing newlines, and literal braces in supplied values.
  Cover both assignment forms, quoted spaces, embedded equals signs, duplicate keys, JSON types,
  nested access, and array iteration. Verify `false` as a string and as a boolean in a conditional.
- **[tests/copy.rs](../tests/copy.rs).** Move the current invalid Jinja fixture from
  `Cargo.toml.j2` to a plain file. Keep its bytes, including CRLF, unchanged. Retain coverage of
  binary files, dotfiles, empty directories, symlinks, executable permissions, and repeat runs.
- **New `tests/render.rs`.** Use the [isolated test home](../tests/common/mod.rs) for both
  examples. Check exact filenames and bytes, nested templates, rendered executable permissions,
  ordinary files alongside rendered files, and unchanged source files. Verify that a bad second
  template, a collision, or invalid UTF-8 fails before any output appears.
- **[tests/cli.rs](../tests/cli.rs).** Check help, repeated and mixed uses of `-D` and `--data`,
  malformed values, missing operands, and duplicate keys. Assert exit codes, stdout, stderr,
  and no writes on failure.
- **Documentation.** Update the README options table, examples, copy rules, generated tree,
  architecture, and TODO checkboxes as each step ships. Explain shell quoting and the change
  for existing `.j2` files. Update [AGENTS.md](../AGENTS.md) with the pure renderer, CLI parsing
  boundary, and the rule that all rendering completes before the first write.
- **Verification.** Run `cargo test --lib`, `cargo test --test render`, and `make check` at each
  step. Inspect `cargo run -- --help` and run the examples against a temporary home. Leave the
  per-type configuration and subsequent TODOs unchecked.
