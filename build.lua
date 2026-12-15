-- The Definition-of-Done gate as buildl targets. One test per gate command; the
-- steps that need more than one command (doc's RUSTDOCFLAGS, the native
-- libraries, the staged cargo tests, the refusal probes) run Lua scripts under
-- `airsl`, never shell. Direct `cargo` needs no plugin: the rust plugin would
-- add `--locked --profile --target-dir` where the gate runs bare, and it
-- cannot build the twin cdylibs anyway (one library name, two feature sets).
local b = buildl
local rust = buildl.use("rust")

-- The shipped binary, release like `cargo install` builds. The one plugin
-- call: artifacts are the plugin's job (it maps the profile to cargo's output
-- folder), while the gate above stays direct cargo and Lua.
rust.binary("airsl", { args = rust.package("airsl-cli"), profile = "release" })

-- docs-check reads the prose, so the cargo tests take every source. Everything
-- else takes only what cargo reads: no member has a build.rs, nothing uses
-- include_str!, and there is no .cargo/config.
local sources = b.sources("**/*")
local rs = b.sources("**/*.rs")
local manifests = b.sources("crates/*/Cargo.toml")

local function rust_with(...)
  local inputs = { "Cargo.toml", "Cargo.lock", "rust-toolchain.toml", rs, manifests }
  for _, extra in ipairs({ ... }) do
    inputs[#inputs + 1] = extra
  end
  return inputs
end

-- Scripts run `--policy trusted`: they are first-party build plumbing, and the
-- confinement boundary is buildl's sandbox (which the old gate lacks entirely).
-- Trusted also keeps interpreter path overrides working as written, where a
-- grant allowlist could only name bare programs.
local function run_lua(script, args)
  local run = { "airsl", "run", "--policy", "trusted", script }
  for _, a in ipairs(args) do
    run[#run + 1] = a
  end
  return run
end

local cargo_env = { HOME = "unkeyed", PATH = "unkeyed" }
local lua_env = { HOME = "unkeyed", PATH = "unkeyed", AIRSL_LUA54 = "unkeyed", AIRSL_LUAJIT = "unkeyed" }
local nvim_env = {
  HOME = "unkeyed",
  PATH = "unkeyed",
  AIRSL_LUA54 = "unkeyed",
  AIRSL_LUAJIT = "unkeyed",
  AIRSL_NVIM = "unkeyed",
}
local rocks_env = {
  HOME = "unkeyed",
  PATH = "unkeyed",
  AIRSL_LUA54 = "unkeyed",
  AIRSL_LUAJIT = "unkeyed",
  AIRSL_LUAROCKS = "unkeyed",
  AIRSL_LUA54_DIR = "unkeyed",
  AIRSL_LUAJIT_DIR = "unkeyed",
}

b.test("fmt-check", {
  inputs = rust_with(),
  run = { "cargo", "fmt", "--all", "--", "--check" },
  env = cargo_env,
  network = true,
})

b.test("clippy-workspace", {
  inputs = rust_with(),
  run = { "cargo", "clippy", "--workspace", "--exclude", "airsl-lua", "--all-targets", "--", "-D", "warnings" },
  env = cargo_env,
  network = true,
})

b.test("clippy-lua54", {
  inputs = rust_with(),
  run = { "cargo", "clippy", "-p", "airsl-lua", "--features", "lua54", "--all-targets", "--", "-D", "warnings" },
  env = cargo_env,
  network = true,
})

b.test("clippy-luajit", {
  inputs = rust_with(),
  run = { "cargo", "clippy", "-p", "airsl-lua", "--features", "luajit", "--all-targets", "--", "-D", "warnings" },
  env = cargo_env,
  network = true,
})

b.test("doc-workspace", {
  inputs = rust_with("tools/with-env.lua"),
  run = run_lua("tools/with-env.lua", {
    "RUSTDOCFLAGS=-D warnings",
    "cargo",
    "doc",
    "--workspace",
    "--exclude",
    "airsl-lua",
    "--no-deps",
  }),
  env = cargo_env,
  network = true,
})

b.test("doc-lua54", {
  inputs = rust_with("tools/with-env.lua"),
  run = run_lua("tools/with-env.lua", {
    "RUSTDOCFLAGS=-D warnings",
    "cargo",
    "doc",
    "-p",
    "airsl-lua",
    "--no-deps",
    "--features",
    "lua54",
  }),
  env = cargo_env,
  network = true,
})

b.test("doc-luajit", {
  inputs = rust_with("tools/with-env.lua"),
  run = run_lua("tools/with-env.lua", {
    "RUSTDOCFLAGS=-D warnings",
    "cargo",
    "doc",
    "-p",
    "airsl-lua",
    "--no-deps",
    "--features",
    "luajit",
  }),
  env = cargo_env,
  network = true,
})

-- One library per Lua ABI, as `native-load` builds them. The .so the check
-- loads is the target's output, and the check itself runs inside the script,
-- so a target that builds but does not load fails.
b.target("native-lua54", {
  inputs = rust_with("tools/native-lib.lua", "crates/airsl-lua/lua/check.lua"),
  outputs = { "native/lua54/airsstack.so" },
  run = run_lua("tools/native-lib.lua", { "lua54", "$out" }),
  env = lua_env,
  network = true,
})

b.target("native-luajit", {
  inputs = rust_with("tools/native-lib.lua", "crates/airsl-lua/lua/check.lua"),
  outputs = { "native/luajit/airsstack.so" },
  run = run_lua("tools/native-lib.lua", { "luajit", "$out" }),
  env = lua_env,
  network = true,
})

-- `test-cargo`: the two libraries arrive as `$deps` and are staged where
-- `native-load` puts them before the cargo tests run.
b.test("test-cargo", {
  inputs = sources,
  deps = { ":native-lua54", ":native-luajit" },
  run = run_lua("tools/test-cargo.lua", { "$deps" }),
  env = lua_env,
  network = true,
})

b.test("test-doc", {
  inputs = rust_with(),
  run = { "cargo", "test", "--workspace", "--exclude", "airsl-lua", "--doc" },
  env = cargo_env,
  network = true,
})

-- `native-refusals`: the same six probes the gate runs. It deps on the
-- libraries the way the gate runs after `native-load`: the probes assume the
-- interpreters exist, and passing libraries prove they do.
b.test("native-refusals", {
  inputs = { "tools/refusals.lua", "tools/native-lib.lua", "crates/airsl-lua/lua/check.lua" },
  deps = { ":native-lua54", ":native-luajit" },
  run = run_lua("tools/refusals.lua", {}),
  env = lua_env,
})

-- `examples`: every Rust example end to end, the appendix transcripts, and the
-- shipped `.lua` sweep. Deliberately outside the gate's five steps, as it was.
b.test("examples", {
  inputs = sources,
  run = run_lua("tools/examples.lua", {}),
  env = cargo_env,
  network = true,
})

-- `nvim-examples`: the Neovim example test by name. Needs `nvim` 0.9 or newer
-- on PATH (or AIRSL_NVIM), like the gate needs its interpreters.
b.test("nvim-examples", {
  inputs = sources,
  deps = { ":native-lua54", ":native-luajit" },
  run = run_lua("tools/nvim-examples.lua", { "$deps" }),
  env = nvim_env,
  network = true,
})

-- `rocks`: both LuaRocks packages built, packed and loaded. Needs luarocks and
-- the network, so it stays out of the gate, as it did.
b.test("rocks", {
  inputs = sources,
  run = run_lua("tools/rocks.lua", {}),
  env = rocks_env,
  network = true,
})
