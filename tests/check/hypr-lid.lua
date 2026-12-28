-- Shuts and opens a laptop's lid with Hyprland's functions made up, and checks which screens are on.
--   nvim -l tests/check/hypr-lid.lua REPO
package.path = arg[1] .. "/hypr/.config/hypr/?.lua;" .. package.path
local on, timers, keys, screens, rule
local function begin(...)
  on, timers, keys, screens, rule = {}, {}, {}, {}, nil
  for _, name in ipairs({ ... }) do screens[name] = true end
  hl = {
    on = function(what, f) on[what] = f end,
    bind = function(key, f, with) assert(with.locked, "works on the lock too"); keys[key] = f end,
    timer = function(f) table.insert(timers, f) end,
    get_monitors = function()
      local all = {}
      for name in pairs(screens) do table.insert(all, { name = name, width = 2880, height = 1800, refresh_rate = 120.0, scale = 2.0, transform = 0 }) end
      return all
    end,
    monitor = function(r) rule = r; screens[r.output] = not r.disabled or nil end,
  }
  package.loaded.lid = nil
  require("lid")
end
local function lid(state) keys["switch:" .. state .. ":Lid Switch"]() end
local function plug(name, there)
  screens[name] = there or nil; on[there and "monitor.added" or "monitor.removed"]()
  local all = timers; timers = {}; for _, f in ipairs(all) do f() end
end
local bad = 0
local function is(want, what)
  local all = {}; for name in pairs(screens) do table.insert(all, name) end; table.sort(all)
  local got = table.concat(all, " ")
  if got == want then io.write("ok: " .. what .. "\n") else bad = 1; io.write("FAILED: " .. what .. ": " .. got .. ", not " .. want .. "\n") end
end

begin("eDP-1"); lid("on"); is("eDP-1", "a laptop alone keeps its screen")
plug("DP-1", true); is("DP-1", "a monitor that comes while the lid is shut takes over")
plug("DP-1", false); is("eDP-1", "and without it the laptop's own is back")
begin("eDP-1", "DP-1"); lid("on"); is("DP-1", "with a monitor the laptop's screen goes with the lid"); lid("on")
lid("off"); is("DP-1 eDP-1", "and comes back with it")
assert(rule.mode == "2880x1800@120.000" and rule.scale == 2.0, "with its size and scale")
plug("DP-1", false); is("eDP-1", "nothing moves while the lid is open")
begin("DP-1", "DP-2"); lid("on"); is("DP-1 DP-2", "a machine without a screen of its own is left alone")
os.exit(bad)
