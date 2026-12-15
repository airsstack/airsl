-- The six refusal probes: a missing interpreter and the four bad check.lua invocations
-- must fail, never pass, with the asserted messages. Run with no arguments.
--
-- Probes 1-2 run last because they clobber this process's interpreter variables
-- (a child sees our overlay, so the bogus value reaches the nested run); the
-- earlier probes need the real ones.
local proc = airsstack.proc
local env = airsstack.env

local function interpreter(var, default)
  local program = env.get(var)
  if program == nil or program == "" then
    return default
  end
  return program
end

local check = "crates/airsl-lua/lua/check.lua"
local usage = "check.lua: usage: <interpreter> check.lua "
  .. "<directory holding the built airsstack library> <lua54|luajit>"

local failures = 0

-- What ran, its result, the text it must contain. A zero exit and any cargo
-- output both fail: the first because the run did not refuse, the second
-- because it refused only after building.
local function expect_refused(what, r, want)
  local output = r.stdout .. r.stderr
  if r.status == 0 then
    print("native-refusals: " .. what .. " exited 0, but it must refuse")
    failures = failures + 1
    return
  end
  if output:find("Finished", 1, true) or output:find("Compiling", 1, true) then
    print(output)
    print("native-refusals: " .. what .. " ran cargo before refusing")
    failures = failures + 1
    return
  end
  if not output:find(want, 1, true) then
    print(output)
    print("native-refusals: " .. what .. " did not print: " .. want)
    failures = failures + 1
  end
end

local lua54 = interpreter("AIRSL_LUA54", "lua5.4")
local luajit = interpreter("AIRSL_LUAJIT", "luajit")

expect_refused("check.lua with no arguments", proc.run({ lua54, check }), usage)
expect_refused(
  "check.lua with an unknown ABI",
  proc.run({ lua54, check, "target/native", "nonsense" }),
  usage
)
expect_refused(
  "check.lua for luajit under Lua 5.4",
  proc.run({ lua54, check, "target/native", "luajit" }),
  "check.lua: this check is for luajit, but the interpreter is Lua 5.4 without jit"
)
expect_refused(
  "check.lua for lua54 under LuaJIT",
  proc.run({ luajit, check, "target/native", "lua54" }),
  "check.lua: this check is for lua54, but the interpreter is Lua 5.1"
)

env.set("AIRSL_LUA54", "airsl-no-such-AIRSL_LUA54")
expect_refused(
  "native-load without Lua 5.4",
  proc.run({ "airsl", "run", "--policy", "trusted", "tools/native-lib.lua", "lua54", "refused-lua54.so" }),
  "native-load: `airsl-no-such-AIRSL_LUA54` was not found; install Lua 5.4 or set AIRSL_LUA54 to its interpreter"
)
env.set("AIRSL_LUA54", lua54)
env.set("AIRSL_LUAJIT", "airsl-no-such-AIRSL_LUAJIT")
expect_refused(
  "native-load without LuaJIT",
  proc.run({ "airsl", "run", "--policy", "trusted", "tools/native-lib.lua", "luajit", "refused-luajit.so" }),
  "native-load: `airsl-no-such-AIRSL_LUAJIT` was not found; install LuaJIT or set AIRSL_LUAJIT to its interpreter"
)

if failures > 0 then
  error("native-refusals: " .. tostring(failures) .. " probe(s) refused wrongly", 0)
end
print("native-refusals: 6 probes refused as they must")
