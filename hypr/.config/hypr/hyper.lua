-- Hyper, which is Caps Lock held (watari/src/hyper.rs). The keymap makes it Ctrl, Super, Alt and Shift, and its
-- letters are in keys.lua as all other keys are. Here is what a bind cannot do: tell the island when Hyper is
-- held alone, so that it shows the letters, and make a tap Escape if that is chosen.
local CAPS, TAP, LOOK, APART = 66, 400, 500, 300
local hyper = {}
local file = io.open((os.getenv("XDG_STATE_HOME") or ((os.getenv("HOME") or "") .. "/.local/state")) .. "/xw/hyper")
for line in file and file:lines() or function() end do hyper[#hyper + 1] = line end
if file then file:close() end

local function say(words) hl.exec_cmd("watari ui hyper " .. words) end
-- When Caps Lock went down, as long as nothing else was pressed; the timer until the letters show; whether they do.
-- Each word is a program of its own, and the later one could be the first to arrive: so they are kept APART.
local alone, waits, shown, settled
local function over()
  alone = nil
  if waits then waits:set_enabled(false) waits = nil end
  if shown then shown = false if settled then say("let") end end
end
local function show()
  waits, shown, settled = nil, true, false
  say("held")
  hl.timer(function() settled = true if not shown then say("let") end end, { timeout = APART, type = "oneshot" })
end
if hyper[1] then
  hl.on("input.keyboard.key", function(code, time, state)
    -- A letter that is still coming up, as in fast typing, does not count.
    if state == 0 and code ~= CAPS then return end
    local tapped = state == 0 and code == CAPS and alone and time - alone < TAP
    over()
    if state == 1 and code == CAPS then
      alone = time
      waits = hl.timer(show, { timeout = LOOK, type = "oneshot" })
    end
    -- To whatever has the keyboard, a window or the island.
    if tapped and hyper[3] == "escape" then hl.dispatch(hl.dsp.send_shortcut({ mods = "", key = "Escape" })) end
  end)
end

return { rules = hyper[1], options = hyper[2] }
