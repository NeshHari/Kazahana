-- Within a screen the pointer stays where it is, whichever window gets the focus (no_warps in
-- hyprland.lua). When the focus moves to another screen, the pointer follows, to the middle of the
-- focused window there. As in xmonad (Custom/MyScreen.hs).
local asked = false
local function follow()
  asked = false
  local here, at = hl.get_active_monitor(), hl.get_monitor_at_cursor()
  if not here or (at and at.name == here.name) then return end
  local w = hl.get_active_window()
  local x, y, wide, high = here.x, here.y, here.width / here.scale, here.height / here.scale
  if here.transform % 2 == 1 then wide, high = high, wide end
  if w and w.monitor and w.monitor.name == here.name then x, y, wide, high = w.at.x, w.at.y, w.size.x, w.size.y end
  hl.dispatch(hl.dsp.cursor.move({ x = math.floor(x + wide / 2), y = math.floor(y + high / 2) }))
end
-- Watari visits every screen when it arranges the windows. Only the last one counts, so wait 1 ms.
hl.on("monitor.focused", function()
  if asked then return end
  asked = true
  hl.timer(follow, { timeout = 1, type = "oneshot" })
end)
