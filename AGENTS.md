# AGENTS.md

This file provides guidance to coding agents when working with code in this repository.

## What this is

`airsl` embeds Lua 5.4 in Rust and lets the **host** decide what a script may reach. Two published
crates in one workspace: `crates/airsl` (the library) and `crates/airsl-cli` (the `airsl` binary —
`run`, `test`, `check`, `doctor`, `ext doctor`/`ext fire`, `lua setup`). A third member,
`crates/airsl-lua`, is the native module: it is not published on crates.io and ships as the LuaRocks
packages `airsstack` and `airsstack-luajit`. A fourth, `crates/docs-check`, is unpublished and holds
only tests that keep the prose true to the code.

Build requirement that is not negotiable: **a C compiler** (`mlua`'s `vendored` feature compiles
Lua 5.4 from C source and links it statically — no system Lua, no `pkg-config`). On Linux and macOS
that is whatever `cc` the platform provides; on `x86_64-pc-windows-msvc` it is MSVC Build Tools,
preinstalled on `windows-latest`.

Running the gate needs more than that: [buildl](https://github.com/airsstack/buildl) and `airsl`
on `PATH` — the `.buildl-version` release of buildl, and `airsl` from this checkout — and the gate
loads the native module into a real Lua 5.4 and a real LuaJIT, so it needs `lua5.4` and `luajit` on
`PATH`, or `AIRSL_LUA54` and `AIRSL_LUAJIT` naming the interpreters. A missing one fails the gate;
it never skips. The build runs on Linux and macOS only; the Windows-only checks (the `### Windows`
output blocks, the `unix-only` markers) are verified by hand on Windows, where `cargo test` still
runs.

## Commands

The gate is [buildl](https://github.com/airsstack/buildl): `build.lua` declares the targets,
`tools/*.lua` holds the steps that need more than one command, and `buildl.toml` holds the ceiling
under which every action runs. CI runs the same commands a developer runs. The first run fetches
the one plugin: `buildl plugins fetch`.

```bash
buildl build //:airsl //:native-lua54 //:native-luajit   # the shipped binary and both native libraries
buildl test --stop //:fmt-check //:clippy-workspace //:clippy-lua54 //:clippy-luajit //:doc-workspace //:doc-lua54 //:doc-luajit //:test-cargo //:test-doc //:native-refusals
        # the gate: fmt, clippy, rustdoc, tests, doctests — all warnings-as-errors
buildl test //:examples         # every Rust example end to end, the appendix transcripts, the shipped .lua sweep (not part of the gate, by design)
buildl test //:nvim-examples    # the Neovim example (needs nvim 0.9+, plus the gate's interpreters; not part of the gate)
buildl test //:rocks            # build, pack and load both LuaRocks packages (not part of the gate, by design)
airsl run --policy trusted tools/dod-crate.lua airsl   # the same five steps scoped to one crate, while iterating
buildl plan //:test-cargo       # what a build would run, and why, without running it
cargo fmt --all                 # the only command that rewrites the tree
cargo clippy --fix --allow-dirty  # apply machine-applicable clippy suggestions, then repeat per ABI below
cargo deny check                # advisories, licenses, duplicates, sources (not part of the gate, by design)
cargo install --path crates/airsl-cli --locked --force   # install the airsl binary from this checkout
```

Anything short of the two gate commands is iteration, not a green result. `-D warnings` in the clippy
targets promotes plain rustc warnings too, which is why there is no plain `cargo build` target, and
doctests need their own run because `--all-targets` excludes them. `--stop` starts nothing new after
the first failure. Bare `buildl test` runs everything, including the LuaRocks and Neovim steps, so the
gate lists its ten targets; keep that list and the CI step in step with each other.

The `guideline-rust` pack ships generic `cargo` gate commands; they do not apply here.
The two commands above are the gate, for the reasons this section gives (the `airsl-lua`
build split, the native libraries, `docs-check`).

The five steps keep their names, but clippy and rustdoc are three targets each, because the native
module is a `cdylib` built against the interpreter's Lua (`mlua`'s `module` feature, which excludes
`vendored` and `send`) and cannot share a Cargo build with the rest. So the workspace is linted and
documented without `airsl-lua`, then `airsl-lua` once with `--features lua54` and once with
`--features luajit`. `//:test-cargo` runs the workspace without `airsl-lua`, plus a bare
`cargo test --all-targets --no-run` that proves `default-members` still leaves it out.
`//:native-lua54` and `//:native-luajit` build the module per ABI and run
`crates/airsl-lua/lua/check.lua` under the real interpreter, which is the module's test because a
module-mode build cannot link a Rust test. The libraries are `//:test-cargo`'s `deps`, staged where
the test expects them, because `docs-check` runs the Lua examples against those copies.
`//:native-refusals` makes the loader and `check.lua` refuse a missing or mismatched interpreter and
requires both a non-zero exit and the message, so a refusal that turned into a pass cannot leave
the gate green. Doctests (`//:test-doc`) skip `airsl-lua` too, since rustdoc cannot test a
`cdylib`.

`//:rocks` is outside the gate: it needs the network and luarocks. It reads `AIRSL_LUAROCKS`
for luarocks and `AIRSL_LUA54` and `AIRSL_LUAJIT` for the interpreters, and `AIRSL_LUA54_DIR` and
`AIRSL_LUAJIT_DIR` when luarocks cannot find an interpreter by itself.

Every buildl action runs in a fresh sandbox with only its declared inputs, so each cargo action
compiles the dependencies again; plain `cargo` keeps its own `target/` and is faster for an edit
loop on one crate. CI caches the cargo registry and rebuilds every action cold from there: no
stale verdict can survive a toolchain or interpreter bump. A change to a `tools/*.lua` script, or
to a CI cache step, is tested on a second, warm run too, not only from a clean tree: run the same
command again locally and require the cached verdicts.

Because `airsl-lua` cannot share a build, a `--workspace` command, an editor's check included, must
add `--exclude airsl-lua`. Bare `cargo build`, `test` and `check` already work, through
`default-members`.

The tests step also runs `crates/docs-check`, the unpublished member that guards the prose. It
checks these seven things and nothing else:

- Each example README's `## Output` block equals what the example prints. Where Windows prints
  something else (a path that starts with a drive), the first block under a `### Windows`
  sub-heading inside `## Output` is what Windows must print instead. An example with no block
  must carry a `no-output` marker file holding the reason, and be named in `EXPECTED_NO_OUTPUT` in
  `crates/docs-check/src/examples/rust.rs`; an example with a `unix-only` marker file must be named
  in `EXPECTED_UNIX_ONLY` there. `//:examples` may compare output with the
  book appendix only, never with an example's README, which this check owns. The Lua examples of
  the native module (`crates/airsl-lua/examples/{common,lua54,luajit,neovim}/<name>/main.lua`) are
  held to the same blocks: `common` runs under Lua 5.4 and LuaJIT and both must print the one
  block, `lua54` and `luajit` under their own, with the module from `target/native/<abi>/` put
  on `LUA_CPATH` and the interpreters from `AIRSL_LUA54` and `AIRSL_LUAJIT`. A missing
  interpreter or an unbuilt module fails and never skips, which is why the native libraries are
  `//:test-cargo`'s `deps`.
  The `neovim` group is compared by a test that is `#[ignore]`d, so that the gate needs no editor;
  `buildl test //:nvim-examples` runs it with `AIRSL_NVIM` (default `nvim`), and CI runs that on Linux
  and macOS.
- Every `.rs` path in a code span of `AGENTS.md` or a README exists, and none carries a line-number
  suffix (cite the symbol in prose instead). A path resolves against the citing document's own
  crate; `AGENTS.md` and the root README resolve from the repository root, so a path into a crate
  there starts with `crates/<name>/`.
- In `AGENTS.md` alone, a module path in a code span (`require::loader`,
  `extension::manifest::validate_entry`) names a module that exists in some workspace crate, and
  the item after it, if any, is declared in that module's source (a `mod`, `fn`, `struct`, `enum`,
  `union`, `trait`, `type`, `const`, `static` or `macro_rules!` item, or a `pub use` that
  re-exports it), with comments and strings ignored, so prose that merely mentions the word does
  not count. Associated items of an `impl` block and items inside a `#[cfg(test)]` module are not
  read, so a method is cited through its type (`extension::loaded::Approved::recheck_entry`). A lone
  snake-case name with an underscore appears somewhere in the `.rs` and `Cargo.toml` files outside
  `crates/docs-check`, unless it is listed with its reason in `ANTI_EXAMPLES` in
  `crates/docs-check/src/citations/module.rs` (for a name this file cites as what not to write).
  Paths into `std`, a dependency or a workspace crate (`airsl::mlua`) and type paths
  (`Policy::trusted()`) are not read.
- Every book `{{#include}}`, `{{#rustdoc_include}}` or `{{#playground}}` directive of a chapter
  points at a file that exists.
- The rockspecs and the versions follow `[workspace.package] version`: `airsl`, `airsl-cli` and
  `airsl-lua` inherit it, `crates/airsl-lua/rockspecs/` holds exactly the two current rockspecs,
  named `<package>-<version>-1.rockspec`, and each one's `package`, `version` and `tag` agree with
  its file name and the release tag `airsl-cli-v<version>`.
- Every address into the published book (`airsstack.github.io/airsl/…` with the `https://`
  scheme) in a `.rs` file under `crates/` outside `crates/docs-check`, in `AGENTS.md`, in
  `CHANGELOG.md` and in a README resolves. A `….html` address names a chapter in `book/src/` that
  `book/src/SUMMARY.md` lists, and its `#anchor`, if any, is the id of one of that chapter's
  headings, derived as `mdbook` derives it. The site root and `index.html` resolve, and an anchor
  on them is checked against the first chapter listed; the generated `print.html` and `404.html`
  resolve; any other address must name a file of `install/`.
- Every target label written in a fenced code block or an inline code span of `AGENTS.md`,
  every `README.md` (the root one and each under `crates/`, the examples' included) or a chapter in
  `book/src/` names a target that `build.lua` declares: a `//:` label followed by the target's
  name. A label glued to a word, a slash or a colon is not a label, and what follows the label is
  ignored, and an indented code block is not read.
  And every target that `build.lua` declares is run in its `//:` label form in a code block or code
  span of this file: the bare `:name` would also be satisfied by prose that merely mentions the
  word. No
  spelling of the removed runner may appear in those documents, in code or in plain text;
  `crates/docs-check/src/targets.rs` lists the spellings.

It does not check that a cited symbol is in the cited file, that the book's prose is true, or
anything else written in backticks. `airsl run --policy trusted tools/dod-crate.lua docs-check`
runs it alone, and needs `lua5.4` and `luajit` as the gate does, because it builds the native
libraries first.

Single test / narrower runs:

```bash
cargo test -p airsl modules::hash          # one module's tests
cargo test -p airsl -- confined_restricts_the_surface --exact
cargo test -p airsl-cli --all-targets
cargo bench -p airsl                       # full timing pass; any other invocation smoke-runs it
```

Exercising the binary during development:

```bash
cargo run -p airsl-cli -- doctor --policy confined
cargo run -p airsl-cli -- run --allow-read . script.lua arg1
cargo run -p airsl-cli -- test  path/        # runs *_test.lua / test_*.lua
cargo run -p airsl-cli -- check path/        # compiles every .lua without running it
```

## Architecture

Three independent layers; collapsing them is the most common mistake. The book's
`book/src/ch09-01-three-layers.md` is the long form.

1. **The VM** — `mlua`, with `airsl`'s default features `lua54`, `vendored` and `send` (and
   `serialize` on `mlua` itself). `luajit` and `module` are used only by the native module. Lua 5.4
   specifically, because only 5.3+ distinguishes integers from floats, which byte-stable JSON
   depends on.
2. **Policy** (`src/sandbox/`) — three separate questions, never one switch: `LanguageSurface`
   (which of *Lua's own* libraries a script sees), `GrantSet`/`FsGrant`/`EnvGrant`/`ProcGrant`
   (what host modules may touch), `ResourceLimits` (memory + instruction ceilings, armed on the
   state before any module installs). `Policy::trusted() / confined() / pure()` are the presets.
3. **The capability surface** (`src/modules/`) — twelve `HostModule` implementations installed as
   subtables of a single Lua global, per-engine and defaulting to `airsstack`.

`src/extension/` sits on top of those three layers: it reads a manifest, bounds the request with a
host-supplied `Ceiling`, asks an `Approver`, and only then builds an ordinary `Engine` under the
negotiated `Policy`. `ExtensionHost::load` (`crates/airsl/src/extension/host.rs`) is the entry
point a host calls; `Extension::approve` followed by `Approved::start`
(`crates/airsl/src/extension/loaded.rs`) is the type-state that proves a denial ran before any
extension code does.

Key seams:

- `Engine::dispatch` (`crates/airsl/src/engine.rs`) is how a host invokes the handlers a script
  registered with `ext.on`. Handlers live in a registry table written by
  `crates/airsl/src/modules/ext.rs`; the engine records the evaluating `ThreadId` so a handler that
  re-enters its own engine gets `Error::Reentrant`, never a deadlock.
- `Engine::builder()` is a **type-state builder** (`crates/airsl/src/builder.rs`,
  `Missing`/`Present`): there is no `build()` until `policy()` has been called, so a sandbox cannot
  be forgotten.
- `HostModule::install(&mlua::Lua, &mlua::Table, &InstallContext)` is the extension seam, and
  `describe` beside it lists the module's Lua surface for editors and the drift check
  (`luals::verify`). `mlua` is re-exported as `airsl::mlua` deliberately — it is part of the
  contract, and a separately declared version produces type errors that never name the real cause.
  `InstallContext` carries the *engine's* policy, so what a module enforces and what `airsl doctor`
  reports cannot diverge.
- `modules::stdlib()` (`crates/airsl/src/modules/stdlib.rs`) is the single list of built-ins; the
  engine, the doctor output, and tests all read it. It is `modules::standalone()` plus `ext`. A new
  module is registered in `modules::standalone`, unless it exists only inside airsl, as `ext` does.
- The filesystem containment rule is written in two places, each the only place for its half.
  `crates/airsl/src/modules/guard.rs` (`PathGuard::resolve`) turns a path a script wrote into the
  absolute, symlink-free path an operation would actually touch.
  `crates/airsl/src/paths/containment.rs` holds the root comparison itself, shared by
  `crates/airsl/src/sandbox/grants.rs`'s `FsGrant::allows_read`/`allows_write` (what `PathGuard`
  consults) and, outside `fs`, by `require::loader`, `extension::manifest::validate_entry` and
  `extension::loaded::Approved::recheck_entry`. Every `fs` call, plus `hash.hash_file` and
  `glob.walk`, funnels through `PathGuard`.
- `require("<root>")` is answered by `require::root` before any other resolution, and through
  `package.loaded` on `Full`.
- `Engine` is `Send + Sync` (with the default `send` feature) and holds a lock spanning a whole
  evaluation (`crates/airsl/src/engine.rs`) — `mlua`'s per-operation locking was memory-safe but not
  correct across the four steps of an eval. A shared engine avoids rebuilding state; it never buys
  parallelism.
- `crates/airsl-lua` is the same modules as a loadable Lua library. Its one expression, in
  `crates/airsl-lua/src/entry.rs`, is `luaopen_airsstack`: it calls `modules::standalone()` and
  `ModuleSet::open` on the interpreter's own Lua state, with trusted authority, so a script gets
  every module but `ext` and no global is set. `crates/airsl-lua/lua/check.lua` is its test. The
  crate has no Rust tests, and `rockspecs/` holds the two rockspecs, the recipes for the two LuaRocks
  packages.
- `crates/airsl-cli/src/lua/` is `airsl lua`: `crates/airsl-cli/src/lua/command.rs` dispatches,
  prints and maps failures to an exit code, `crates/airsl-cli/src/lua/native.rs` decides which
  package `--native` installs and what each refusal says without spawning anything, and
  `crates/airsl-cli/src/lua/luarocks.rs` is the only process spawn in the CLI, behind a trait so
  every refusal is tested with a scripted luarocks.
- Engine reuse is ~30× cheaper than rebuilding, so it is an API-shape decision. Per-evaluation:
  instruction counter, `arg` table, `require` root. Persisted across evaluations: the `require`
  module cache (keyed by canonical path), Lua globals a script wrote.

`crates/docs-check` sits outside all of this. It has no runtime code and nothing depends on it; it
is a workspace member of its own, never published and never in a release archive, because its
checks read the whole repository (this file, every README, the book, the examples) and so belong
to no one crate. `//:test-cargo` runs it with everything else.

## Conventions

- **Every module is a capability.** `path` needs no authority, `fs` does, so they are separate
  modules rather than one convenient namespace. A change that makes a module need a grant it did not
  need before is a design decision, not a detail.
- **Enforcement lives in Rust, never in Lua.** The grant is checked inside the host function before
  the operation. Lua holds strings, never handles.
- **A module is always present, even ungranted.** It refuses each call with a message naming what
  *was* granted. Absence would make `if airsstack.fs then` mean "am I allowed" instead of "does this
  runtime have it".
- **Determinism is a correctness property.** Sorted keys, sorted directory listings, C-locale byte
  ordering; `os.setlocale` is withheld below `trusted` because `strcoll` would silently change every
  subsequent `table.sort`.
- **A resource breach is not a script failure.** `Error::MemoryLimit` / `Error::InstructionLimit`
  are classified structurally (the engine's counter and the VM error chain — never message text),
  and the CLI reports a breach even under `--fail-open`.

### Code style the lints enforce

Workspace lints: `unsafe_code = forbid`, `clippy::pedantic` + `nursery` warn, `unwrap_used` and
`panic` deny, `missing_docs`/`missing_errors_doc`/`missing_panics_doc` warn. Consequences:

- No `unwrap`/`expect`/`panic!` in library code. Test modules opt out at the top with
  `#![expect(clippy::unwrap_used, reason = "...")]` — every `expect` attribute carries a `reason`.
- Every public item is documented, and every fallible function has an `# Errors` section naming the
  variant it returns.
- **Module doc comments follow a fixed shape**: what it is, *why it exists as its own module*, then
  a `Responsibilities:` list and a `Non-responsibilities:` line. Match this when adding a file.
- Tests live inline in `#[cfg(test)] mod tests` (there are no `tests/` directories), and test names
  are sentences describing the behaviour — `confined_restricts_the_surface_and_imposes_both_ceilings`,
  not `test_confined`.
- Comments explain *why*, at the level of the decision, not what the line does. The existing
  comments in `Cargo.toml`, `build.lua`, `tools/*.lua` and `.github/workflows/ci.yml` are the standard.

### Documentation

User documentation is **The airsl Book**, an mdBook in `book/` published to
<https://airsstack.github.io/airsl/> by `.github/workflows/pages.yml`, alongside the `install/`
scripts. `mdbook serve book --open` serves it locally, with `mdbook` installed; `book/book/` is
build output and is ignored. Reference is the rustdoc, not the book.

The book is written for a reader using `airsl`, not for one maintaining it:

- Plain, short sentences that tell the reader what to do and what happens. It describes what the
  code does now; no `file:line` citations, no implemented/proposed status, no history of how a
  decision was reached, no internal vocabulary.
- Each chapter carries its own small, self-contained example. Every Lua snippet, CLI transcript and
  Rust example is run against the current checkout before it lands, and output is pasted, not
  written from memory.
- A fact lives in one chapter; other chapters link to it rather than restate it.

The four READMEs (root, `crates/airsl`, `crates/airsl-cli` and `crates/airsl-lua`) are short front
doors into the book. `crates/airsl` and `crates/airsl-cli` render on crates.io, and
`crates/airsl-lua`, which is not published there, renders on GitHub; all of them link to the book
with absolute `https://airsstack.github.io/airsl/…` URLs. The crates.io ones carry Rust examples that
are complete programs rather than rustdoc snippets with hidden `#` lines. They are not doctested,
so compile any example you change in them.

Quoted measurements are a snapshot from `cargo bench -p airsl` on one machine, not a guarantee.

Commits follow Conventional Commits with a scope naming the affected area (`fix(ci):`,
`chore(workspace):`, `docs:`).

## Working in this repository with agents

- The main thread is for discussion with the author and progress reports only. Every job goes to a
  subagent, however small: reading or searching files, probes, builds, gate runs, edits, status
  flips, and verification. Batch independent jobs into parallel subagents.
- The main thread reports only the outcome of each job, never the job's raw output.
- Keep the author's machine responsive: cargo runs with `CARGO_BUILD_JOBS=2`, buildl runs two
  actions at a time (`workers` in `buildl.toml`) and one gate run at a time, at most one Docker
  container runs at once, and no emulated-architecture builds run locally (use a CI runner for
  another architecture).

## Agent setup

Project config for coding tools (`.claude/`, `.agents/`, `.muse/`) is generated by
[agentstacks](https://github.com/airsstack/agentstacks) from `agentstacks.toml` and its
`agentstacks.lock`. Never edit a generated file by hand: change the manifest, run
`agentstacks plan` to review, then `agentstacks apply`. `agentstacks doctor` reports drift.
