-- Builds, packs and loads both LuaRocks packages of the native module: the
-- `rocks` step. Run with no arguments.
--
-- Every tool and rockspec is looked up before anything builds, so a missing one
-- is reported at once and not after the first package's compile. `pack` writes
-- into the working directory, so each rock is moved into `target/rocks/dist`
-- after its pack; every run starts from an empty `target/rocks`.
local proc = airsstack.proc
local fs = airsstack.fs
local env = airsstack.env

local function run_or_fail(argv)
  local r = proc.run(argv)
  io.write(r.stdout)
  io.stderr:write(r.stderr)
  if r.status ~= 0 then
    error(table.concat(argv, " ") .. " exited with status " .. tostring(r.status))
  end
  return r
end

local function find_tool(var, default, what, kind)
  local program = env.get(var)
  if program == nil or program == "" then
    program = default
  end
  if proc.which(program) == nil then
    error(
      "rocks: `" .. program .. "` was not found; install " .. what .. " or set " .. var .. " to its " .. kind,
      0
    )
  end
  return program
end

local function escape(pattern)
  return pattern:gsub("%W", "%%%0")
end

local function find_rockspec(package)
  local dir = "crates/airsl-lua/rockspecs"
  local pattern = "^" .. escape(package) .. "%-[0-9].*%-1%.rockspec$"
  local matches = {}
  for _, name in ipairs(fs.list(dir)) do
    if name:match(pattern) then
      matches[#matches + 1] = name
    end
  end
  table.sort(matches)
  if #matches == 0 then
    error("rocks: no `" .. package .. "-<version>-1.rockspec` in `" .. dir .. "`", 0)
  end
  if #matches > 1 then
    error(
      "rocks: "
        .. tostring(#matches)
        .. " files match `"
        .. package
        .. "-<version>-1.rockspec` in `"
        .. dir
        .. "` ("
        .. table.concat(matches, ", ")
        .. "); docs-check allows one per package",
      0
    )
  end
  return dir .. "/" .. matches[1], matches[1]
end

local luarocks = find_tool("AIRSL_LUAROCKS", "luarocks", "LuaRocks", "path")
local lua54 = find_tool("AIRSL_LUA54", "lua5.4", "Lua 5.4", "interpreter")
local luajit = find_tool("AIRSL_LUAJIT", "luajit", "LuaJIT", "interpreter")
local rockspec54, name54 = find_rockspec("airsstack")
local rockspecjit, namejit = find_rockspec("airsstack-luajit")
-- The base name without `<package>-` and `-1.rockspec`, the latter being 11 characters.
local version54 = name54:sub(#"airsstack" + 2, #name54 - 11)
local versionjit = namejit:sub(#"airsstack-luajit" + 2, #namejit - 11)

if fs.exists("target/rocks") then
  local ok, err = pcall(fs.remove_dir, "target/rocks")
  if not ok then
    error("rocks: could not remove `target/rocks`: " .. tostring(err))
  end
end
fs.mkdir("target/rocks/dist")

local function build_package(package, rockspec, version, abi, lua_version, lua_dir_var, interpreter)
  local tree = "target/rocks/" .. abi
  local lua_dir = env.get(lua_dir_var)
  if lua_dir == nil then
    lua_dir = ""
  end
  local make = { luarocks, "--lua-version", lua_version }
  if lua_dir ~= "" then
    make[#make + 1] = "--lua-dir"
    make[#make + 1] = lua_dir
  end
  make[#make + 1] = "make"
  make[#make + 1] = "--tree"
  make[#make + 1] = tree
  make[#make + 1] = rockspec
  run_or_fail(make)

  local pack = { luarocks, "--lua-version", lua_version }
  if lua_dir ~= "" then
    pack[#pack + 1] = "--lua-dir"
    pack[#pack + 1] = lua_dir
  end
  pack[#pack + 1] = "--tree"
  pack[#pack + 1] = tree
  pack[#pack + 1] = "pack"
  pack[#pack + 1] = package
  pack[#pack + 1] = version .. "-1"
  run_or_fail(pack)

  local rock = "^" .. escape(package .. "-" .. version .. "-1") .. "%."
  for _, name in ipairs(fs.list(".")) do
    if name:match(rock) then
      fs.rename(name, "target/rocks/dist/" .. name)
    end
  end

  run_or_fail({ interpreter, "crates/airsl-lua/lua/check.lua", tree .. "/lib/lua/" .. lua_version, abi })
end

build_package("airsstack", rockspec54, version54, "lua54", "5.4", "AIRSL_LUA54_DIR", lua54)
build_package("airsstack-luajit", rockspecjit, versionjit, "luajit", "5.1", "AIRSL_LUAJIT_DIR", luajit)
