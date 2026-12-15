-- Builds the airsstack native module for one Lua ABI and loads it into the real
-- interpreter: what one `//:native-*` target runs.
-- usage: airsl run tools/native-lib.lua <lua54|luajit> <output .so path>
--
-- The interpreter lookup refuses before any build with level-0 errors, so no position prefix,
-- and the refusal probes run this same file. There is no Windows branch: buildl runs on Linux
-- and macOS only, so the built library is libairsstack.so or libairsstack.dylib.
local proc = airsstack.proc
local fs = airsstack.fs

local abi, out = arg[1], arg[2]
if (abi ~= "lua54" and abi ~= "luajit") or out == nil then
  error("usage: native-lib.lua <lua54|luajit> <output .so path>", 0)
end

local var = abi == "lua54" and "AIRSL_LUA54" or "AIRSL_LUAJIT"
local default = abi == "lua54" and "lua5.4" or "luajit"
local what = abi == "lua54" and "Lua 5.4" or "LuaJIT"

local program = airsstack.env.get(var)
if program == nil or program == "" then
  program = default
end
-- `which` answers nil for a bare name and for a path alike when nothing runs,
-- which is what "missing" means here.
if proc.which(program) == nil then
  error(
    "native-load: `"
      .. program
      .. "` was not found; install "
      .. what
      .. " or set "
      .. var
      .. " to its interpreter",
    0
  )
end

local function run_or_fail(argv)
  local r = proc.run(argv)
  io.write(r.stdout)
  io.stderr:write(r.stderr)
  if r.status ~= 0 then
    error(table.concat(argv, " ") .. " exited with status " .. tostring(r.status))
  end
end

run_or_fail({ "cargo", "build", "-p", "airsl-lua", "--features", abi, "--target-dir", "native-build" })

local built = "native-build/debug/libairsstack.so"
if not fs.is_file(built) then
  built = "native-build/debug/libairsstack.dylib"
end
if not fs.is_file(built) then
  error("native-load: no built library under native-build/debug (want libairsstack.so or libairsstack.dylib)")
end

local dir = airsstack.path.dirname(out)
fs.mkdir(dir)
fs.copy(built, out)
run_or_fail({ program, "crates/airsl-lua/lua/check.lua", dir, abi })
