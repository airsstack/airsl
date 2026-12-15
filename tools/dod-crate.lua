-- The gate scoped to one crate, run by hand while iterating (it takes an argument, so it
-- is not a buildl target): `airsl run --policy trusted tools/dod-crate.lua <crate-name>`.
--
-- `airsl-lua` takes a branch of its own: it is a module-mode `cdylib`, so it
-- runs clippy and rustdoc once per Lua ABI and then the native load and the
-- refusal probes, whose interpreter checks are its test. `docs-check` builds
-- the native module first, because its guards run the Lua examples against it.
-- A crate without `src/lib.rs` has no doctests; `cargo test --doc` fails
-- outright on it rather than reporting zero, so that step is skipped by name.
local proc = airsstack.proc
local fs = airsstack.fs
local env = airsstack.env

local crate = arg[1]
if crate == nil or crate == "" then
  error("usage: airsl run --policy trusted tools/dod-crate.lua <crate-name>", 0)
end

local function run_or_fail(argv)
  local r = proc.run(argv)
  io.write(r.stdout)
  io.stderr:write(r.stderr)
  if r.status ~= 0 then
    error(table.concat(argv, " ") .. " exited with status " .. tostring(r.status))
  end
  return r
end

local function native_load()
  run_or_fail({
    "airsl",
    "run",
    "--policy",
    "trusted",
    "tools/native-lib.lua",
    "lua54",
    "target/native/lua54/airsstack.so",
  })
  run_or_fail({
    "airsl",
    "run",
    "--policy",
    "trusted",
    "tools/native-lib.lua",
    "luajit",
    "target/native/luajit/airsstack.so",
  })
end

run_or_fail({ "cargo", "fmt", "-p", crate, "--", "--check" })
if crate == "docs-check" then
  native_load()
end
if crate == "airsl-lua" then
  run_or_fail({ "cargo", "clippy", "-p", "airsl-lua", "--features", "lua54", "--all-targets", "--", "-D", "warnings" })
  run_or_fail({ "cargo", "clippy", "-p", "airsl-lua", "--features", "luajit", "--all-targets", "--", "-D", "warnings" })
  env.set("RUSTDOCFLAGS", "-D warnings")
  run_or_fail({ "cargo", "doc", "-p", "airsl-lua", "--no-deps", "--features", "lua54" })
  run_or_fail({ "cargo", "doc", "-p", "airsl-lua", "--no-deps", "--features", "luajit" })
  env.set("RUSTDOCFLAGS", nil)
  native_load()
  run_or_fail({ "airsl", "run", "--policy", "trusted", "tools/refusals.lua" })
  return
end
run_or_fail({ "cargo", "clippy", "-p", crate, "--all-targets", "--", "-D", "warnings" })
env.set("RUSTDOCFLAGS", "-D warnings")
run_or_fail({ "cargo", "doc", "-p", crate, "--no-deps" })
env.set("RUSTDOCFLAGS", nil)
run_or_fail({ "cargo", "test", "-p", crate, "--all-targets" })
local lib = "crates/" .. crate .. "/src/lib.rs"
if fs.is_file(lib) then
  run_or_fail({ "cargo", "test", "-p", crate, "--doc" })
else
  print("doctest step skipped: " .. crate .. " has no library target (no " .. lib .. ")")
end
