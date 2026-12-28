-- Plays Hyprland's events around the curtain in their order, and checks which window has the keyboard in the end.
--   nvim -l tests/check/hypr-curtain.lua REPO
package.path = arg[1] .. "/hypr/.config/hypr/?.lua;" .. package.path
local on, timers, windows, active, tiled
local function choose(w) active = w; if w ~= "pad" then tiled = w end; for _, f in ipairs(on["window.active"] or {}) do f({ address = w }) end end
local function begin(has)
  on, timers, active = {}, {}, has
  windows = { used = true, other = true, floats = true, pad = true }
  hl = {
    on = function(what, f) on[what] = on[what] or {}; table.insert(on[what], f) end,
    timer = function(f) table.insert(timers, f) end,
    get_active_window = function() return active and { address = active } end,
    get_window = function(s)
      local w = s:gsub("^address:", "")
      return windows[w] and { floating = w == "pad", workspace = { id = 1 } } or nil
    end,
    dispatch = function(f) f() end,
    dsp = { focus = function(o) return function() choose((o.window:gsub("^address:", ""))) end end },
  }
  package.loaded.curtain = nil
  watari_curtain_gone = function() end
  require("curtain")
end
-- What Hyprland does when a surface closes: it sends the event, and if the pointer was on the surface, it focuses
-- the last window again and then the one under the pointer.
local function close(name, pointer)
  for _, f in ipairs(on["layer.closed"]) do f({ namespace = name }) end
  if pointer then if active then choose(active) end; choose(pointer) end
end
local function later() local all = timers; timers = {}; for _, f in ipairs(all) do f() end end
local bad = 0
local function is(want, what)
  if active == want then io.write("ok: " .. what .. "\n") else bad = 1; io.write("FAILED: " .. what .. ": " .. tostring(active) .. " has the keyboard, not " .. tostring(want) .. "\n") end
end

begin("used"); close("island-curtain", "floats"); later()
is("used", "the window that had the keyboard gets it back")
begin("used"); close("island-curtain", "floats"); close("island-curtain"); later()
is("used", "the same with two screens, when the curtain under the pointer closes first")
begin("used"); close("island-curtain"); close("island-curtain", "floats"); later()
is("used", "the same when it closes last")
begin("used"); close("island-curtain", "floats"); later(); close("island-curtain"); later()
is("used", "the same when the second closes only after the first is dealt with")
begin("used"); close("island-curtain", "floats"); choose("other"); later()
is("other", "a window you have chosen since keeps it")
begin("used"); close("island-curtain", "floats"); choose("other"); close("island-curtain"); later()
is("other", "also if you chose it before the second curtain closed")
begin("used"); close("island-curtain"); watari_curtain_gone(); choose("other"); later()
is("other", "a window watari chooses before the timer runs out keeps it")
begin("used"); close("island-curtain", "floats"); watari_curtain_gone()
is("used", "Hyprland's own choice is undone before watari goes on")
-- Not covered: you choose a window in that same millisecond while Hyprland changes nothing. With the curtains that
-- cannot happen, as there is one on every screen and so the pointer is always on one.
begin("used"); close("island-curtain", "floats"); windows.used = nil; later()
is("floats", "a window that has closed since does not get it")
begin("other"); choose("used"); close("island-veil", "floats"); later()
is("used", "a window that has just opened keeps it when any other surface goes")
begin("other"); choose("used"); choose("pad"); close("island-veil", "floats"); later()
is("pad", "the same with one that floats")
active = tiled
is("used", "and when it closes, the window you were in before has the keyboard")
begin("used"); close("island-veil"); choose("other"); for _, f in ipairs(on["workspace.active"]) do f({ id = 2 }) end; later()
is("other", "another workspace you go to in the same moment is left to you")
begin(nil); close("island-curtain", "floats"); later()
is("floats", "nothing is done if no window had it")
os.exit(bad)
