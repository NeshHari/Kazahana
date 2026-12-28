-- When a surface over the windows closes with the pointer on it, Hyprland focuses the window under the
-- pointer, as if you had gone there: when the island's curtain goes after a crossing or a change of
-- theme, and also when something of the island's goes that you never saw, just as you open a window.
-- This gives the focus back to the window that had it, unless you have chosen another.
local d = hl.dsp
-- Until that is done: the window that had the focus, and the one Hyprland gave it to.
local had, got
-- The window in use now and the one before it, without those Hyprland chose in this way.
local used, before
-- Watari calls this too, before it arranges the windows after a crossing (watari/src/put.rs), as
-- the windows it focuses after that are not Hyprland's choice.
function watari_curtain_gone()
  local was, taken, now = had, got, hl.get_active_window()
  had, got = nil, nil
  local back = taken and now and now.address == taken and hl.get_window("address:" .. was)
  if not back then return end
  -- Closing a floating window leads to the last one used that is not. That is not to be Hyprland's choice either.
  local last = back.floating and before and hl.get_window("address:" .. before)
  if last and last.workspace and back.workspace and last.workspace.id == back.workspace.id then
    hl.dispatch(d.focus({ window = "address:" .. before }))
  end
  hl.dispatch(d.focus({ window = "address:" .. was }))
end

hl.on("layer.closed", function()
  local now = hl.get_active_window()
  if not now then return end
  if had then
    -- Another one, such as the curtain of the next screen, a moment later. The focus Hyprland moved after the first
    -- one does not count as your choice.
    if now.address ~= had and now.address ~= got then had, got = now.address, nil end
    return
  end
  had = now.address
  hl.timer(watari_curtain_gone, { timeout = 1, type = "oneshot" })
end)
hl.on("window.active", function(w)
  if had and not got and w and w.address ~= had then got = w.address
  elseif w and w.address ~= used and w.address ~= got then used, before = w.address, used end
end)
-- Going to another workspace is a choice, and nothing takes you back from there.
hl.on("workspace.active", function() had, got = nil, nil end)
