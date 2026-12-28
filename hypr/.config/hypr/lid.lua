-- The lid of a laptop. Under a shut one nobody sees the laptop's own screen: with another one connected it leaves the
-- layout, and its windows go there. Alone it stays, as the machine goes to sleep then (logind). Minato and niri do the
-- same by themselves.
local shut, off = false, nil

local function own(name)
  return name:match("^eDP") or name:match("^LVDS") or name:match("^DSI")
end

local function settle()
  local mine, others = nil, 0
  for _, m in ipairs(hl.get_monitors()) do
    if own(m.name) then mine = m elseif m.name ~= "FALLBACK" then others = others + 1 end
  end
  if off and (not shut or others == 0) then
    local back = off
    off = nil
    hl.monitor(back)
  elseif shut and not off and mine and others > 0 then
    off = { output = mine.name, disabled = false, position = "auto", scale = mine.scale, transform = mine.transform,
      mode = ("%dx%d@%.3f"):format(mine.width, mine.height, mine.refresh_rate) }
    hl.monitor({ output = mine.name, disabled = true })
  end
end

for state, is in pairs({ on = true, off = false }) do
  hl.bind("switch:" .. state .. ":Lid Switch", function() shut = is; settle() end, { locked = true })
end
-- Later: the list of the screens is right only then.
local function later() if shut then hl.timer(settle, { timeout = 200, type = "oneshot" }) end end
hl.on("monitor.added", later)
hl.on("monitor.removed", later)
