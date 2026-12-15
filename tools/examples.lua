-- Runs every Rust example end to end, checks the book appendix's transcripts, and
-- compiles and tests every shipped .lua: the `examples` step. Run with no arguments.
--
-- Discovery is by directory: an example is a directory holding `main.rs`.
-- There is no unix-only branch: buildl runs on unix only, so nothing skips;
-- docs-check still guards the marker files and their lists. Stdin is EOF, as
-- it is under CI, so an example that reads stdin sees end of stream.
local proc = airsstack.proc
local fs = airsstack.fs
local path = airsstack.path

local function run_or_fail(argv)
  local r = proc.run(argv)
  io.write(r.stdout)
  io.stderr:write(r.stderr)
  if r.status ~= 0 then
    error(table.concat(argv, " ") .. " exited with status " .. tostring(r.status))
  end
  return r
end

local examples = fs.list("crates/airsl/examples")
table.sort(examples)
for _, name in ipairs(examples) do
  if fs.is_file(path.join("crates/airsl/examples", name, "main.rs")) then
    print("--- " .. name)
    local r = proc.run({ "cargo", "run", "-q", "-p", "airsl", "--example", name })
    io.write(r.stdout)
    if r.status ~= 0 then
      io.stderr:write(r.stderr)
      error("example " .. name .. " exited with status " .. tostring(r.status))
    end
  end
end

-- Whether `actual` (what `what` printed) appears verbatim in `file`. An empty
-- output fails at once: it would be contained in any file, so it would pass
-- while proving nothing. A mismatch echoes the actual output, so a failing run
-- shows what to paste rather than only that it differs, and is returned rather
-- than raised: the caller counts mismatches and fails once at the end, so one
-- run names every transcript that drifted.
local function assert_documented(what, actual, file)
  local shown = fs.read(file):gsub("\r\n", "\n")
  actual = actual:gsub("\r\n", "\n")
  if actual == "" then
    error(what .. ": printed nothing, so there is nothing for " .. file .. " to show")
  end
  if not shown:find(actual, 1, true) then
    print("--- actual output of " .. what)
    print(actual)
    print("--- DRIFT: " .. what .. ": its output does not appear verbatim in " .. file)
    return false
  end
  return true
end

local drifted = 0
local probe = "book/src/surfaces.lua"
local appendix = "book/src/appendix-06-surfaces.md"

print("--- appendix F, trusted")
local r = run_or_fail({ "cargo", "run", "-q", "-p", "airsl-cli", "--", "run", "--policy", "trusted", probe })
if not assert_documented("airsl run --policy trusted", r.stdout, appendix) then
  drifted = drifted + 1
end
print("--- appendix F, confined")
r = run_or_fail({ "cargo", "run", "-q", "-p", "airsl-cli", "--", "run", "--policy", "confined", probe })
if not assert_documented("airsl run --policy confined", r.stdout, appendix) then
  drifted = drifted + 1
end
print("--- appendix F, pure")
r = run_or_fail({
  "cargo",
  "run",
  "-q",
  "-p",
  "airsl-cli",
  "--",
  "run",
  "--policy",
  "pure",
  "--allow-access",
  "stdout",
  probe,
})
if not assert_documented("airsl run --policy pure --allow-access stdout", r.stdout, appendix) then
  drifted = drifted + 1
end

if drifted > 0 then
  error(
    tostring(drifted)
      .. " transcript(s) differ from what the program printed; each is named above with its actual output"
  )
end

print("--- airsl check")
run_or_fail({ "cargo", "run", "-q", "-p", "airsl-cli", "--", "check", "crates/airsl/examples/" })
print("--- airsl test")
run_or_fail({ "cargo", "run", "-q", "-p", "airsl-cli", "--", "test", "crates/airsl/examples/" })
