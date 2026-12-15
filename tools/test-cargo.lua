-- Stages the two native libraries where `native-load` puts them, then runs the
-- cargo tests: the `test-cargo` step.
-- usage: airsl run tools/test-cargo.lua <lua54 .so> <luajit .so>
--
-- docs-check resolves `target/native/<abi>` from its own manifest dir, which in
-- the buildl sandbox is this action's own tree, so the libraries arrive as
-- arguments (the target's `$deps`) and are copied into place here.
local proc = airsstack.proc
local fs = airsstack.fs

local lib54, libjit = arg[1], arg[2]
if lib54 == nil or libjit == nil then
  error("usage: test-cargo.lua <lua54 .so> <luajit .so>", 0)
end

local function run_or_fail(argv)
  local r = proc.run(argv)
  io.write(r.stdout)
  io.stderr:write(r.stderr)
  if r.status ~= 0 then
    error(table.concat(argv, " ") .. " exited with status " .. tostring(r.status))
  end
end

-- The `--no-run` line goes first so cargo itself creates (and tags) `target/`:
-- docs-check finds the target dir through CACHEDIR.TAG, which cargo writes
-- only when it creates the directory, and staging the libraries first would
-- leave an untagged `target/` the guard refuses. The old task gets its tag as
-- a side effect of native-load's `--target-dir target/native-build` build.
run_or_fail({ "cargo", "test", "--all-targets", "--no-run" })
fs.mkdir("target/native/lua54")
fs.mkdir("target/native/luajit")
fs.copy(lib54, "target/native/lua54/airsstack.so")
fs.copy(libjit, "target/native/luajit/airsstack.so")
run_or_fail({ "cargo", "test", "--workspace", "--exclude", "airsl-lua", "--all-targets" })
