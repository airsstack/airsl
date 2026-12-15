-- Runs a program with one environment variable set.
-- usage: airsl run tools/with-env.lua NAME=VALUE program args...
--
-- Buildl targets cannot set variables (their `env` only passes yours through),
-- so the doc steps run through here for RUSTDOCFLAGS. What the program prints
-- is forwarded, so `buildl log` reads like the old gate's output.
local proc = airsstack.proc

local assignment = arg[1]
if assignment == nil then
  error("usage: with-env.lua NAME=VALUE program args...", 0)
end
local name, value = assignment:match("^([^=]+)=(.*)$")
if name == nil then
  error("with-env.lua: want NAME=VALUE, got " .. assignment, 0)
end
if arg[2] == nil then
  error("usage: with-env.lua NAME=VALUE program args...", 0)
end

airsstack.env.set(name, value)

local argv = table.pack(table.unpack(arg, 2))
local r = proc.run(argv)
io.write(r.stdout)
io.stderr:write(r.stderr)
if r.status ~= 0 then
  error(table.concat(argv, " ", 1, argv.n) .. " exited with status " .. tostring(r.status))
end
