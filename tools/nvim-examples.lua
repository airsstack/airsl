-- Runs the Neovim example test by name and requires it to pass: the
-- `nvim-examples` step.
-- usage: airsl run tools/nvim-examples.lua <lua54 .so> <luajit .so>
--
-- The libraries arrive as arguments (the target's `$deps`) and are staged where
-- `native-load` puts them, because the test loads the luajit module. `AIRSL_NVIM`
-- names the Neovim, `nvim` by default; the Rust test reads it, not this script.
local proc = airsstack.proc
local fs = airsstack.fs

local lib54, libjit = arg[1], arg[2]
if lib54 == nil or libjit == nil then
  error("usage: nvim-examples.lua <lua54 .so> <luajit .so>", 0)
end

fs.mkdir("target/native/lua54")
fs.mkdir("target/native/luajit")
fs.copy(lib54, "target/native/lua54/airsstack.so")
fs.copy(libjit, "target/native/luajit/airsstack.so")

local r = proc.run({
  "cargo",
  "test",
  "--workspace",
  "--exclude",
  "airsl-lua",
  "--lib",
  "--",
  "--ignored",
  "--exact",
  "examples::lua::tests::every_neovim_example_readme_output_block_equals_what_it_prints",
})
io.write(r.stdout)
io.stderr:write(r.stderr)
if r.status ~= 0 then
  error("nvim-examples: the Neovim example test failed")
end
if not r.stdout:find("test result: ok. 1 passed", 1, true) then
  error("nvim-examples: no test passed; the test it selects by name was not found")
end
