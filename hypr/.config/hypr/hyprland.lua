-- Hyprland with the keys, colours and motion of the xmonad desktop.
-- Super+D goes to another desktop.

-- A file that Watari keeps in ~/.local/state, or nil if there is none.
local function kept(name)
  local state = os.getenv("XDG_STATE_HOME") or ((os.getenv("HOME") or "") .. "/.local/state")
  return io.open(state .. "/" .. name)
end

hl.monitor({ output = "", mode = "preferred", position = "auto", scale = "auto" })
-- Watari chooses the scale of each screen, the same on every desktop, and sets it by
-- calling xw_screen (watari/src/screens.rs). The scales it knew before the start are in a
-- file, so that even the first frame is right.
do
  local file = kept("watari/scales")
  for line in file and file:lines() or function() end do
    local name, scale = line:match("^(%S+) = ([%d.]+)$")
    if name then hl.monitor({ output = name, mode = "preferred", position = "auto", scale = tonumber(scale) }) end
  end
  if file then file:close() end
end
function xw_screen(name, scale, mode, transform)
  hl.monitor({ output = name, mode = mode, position = "auto", scale = scale, transform = transform })
end
-- A reload forgets the modes and rotations set since the start, so ask Watari for them again.
hl.on("config.reloaded", function() hl.exec_cmd("watari screens fit") end)
-- Watari starts Hyprland with the pointer of the theme.
hl.env("XCURSOR_THEME", os.getenv("XCURSOR_THEME") or "xw-pointer")
hl.env("XCURSOR_SIZE", os.getenv("XCURSOR_SIZE") or "24")
hl.env("QT_QPA_PLATFORM", "wayland;xcb")
hl.env("QT_QPA_PLATFORMTHEME", "qt6ct")
hl.env("ELECTRON_OZONE_PLATFORM_HINT", "auto")

-- Starts the island, the clipboard and the rest, and restarts any that ends.
hl.on("hyprland.start", function() hl.exec_cmd("watari parts") end)

-- The keyboard layout of this machine, from Watari (watari/src/keyboard.rs). To use another, set it in own.lua.
local function keyboard(what, usual) return os.getenv("XKB_DEFAULT_" .. what) or usual or "" end
-- With Caps Lock as Hyper, if that is on.
local hyper = require("hyper")

hl.config({
  general = {
    border_size = 2, gaps_in = 5, gaps_out = 10, layout = "master", resize_on_border = true,
    col = { active_border = "rgba(89b4faff)", inactive_border = "rgba(1e1e2eff)" },
  },
  decoration = {
    rounding = 8, rounding_power = 2.4,
    shadow = { enabled = true, range = 30, render_power = 3, offset = { 0, 12 }, color = "rgba(000000e6)" }, -- the theme's, below
    blur = { enabled = true, size = 6, passes = 3, vibrancy = 0.17 },
  },
  input = { kb_layout = keyboard("LAYOUT", "us"), kb_model = keyboard("MODEL"), kb_variant = keyboard("VARIANT"), kb_options = hyper.options or keyboard("OPTIONS"), kb_rules = hyper.rules or keyboard("RULES"),
    repeat_delay = 350, repeat_rate = 35, follow_mouse = 2, touchpad = { natural_scroll = true } },
  misc = { disable_hyprland_logo = true, disable_splash_rendering = true, disable_watchdog_warning = true, force_default_wallpaper = 0, background_color = "rgba(11111bff)" },
  -- The pointer is hidden while you type, and does not jump to a window that gets the focus (pointer.lua).
  cursor = { hide_on_key_press = true, no_warps = true },
  ecosystem = { no_update_news = true, no_donation_nag = true },
  -- Splits keep their direction, as in xmonad's BSP. Without this Super+Alt+R does nothing.
  dwindle = { preserve_split = true },
})

-- The colours of a theme (themes.lua, written by themes/build). watari theme
-- calls this through hyprctl eval when the theme changes; at start it takes
-- the one chosen last.
local themes = require("themes")
local asking
function xw_theme(name)
  local t = themes[name] or themes.dark
  hl.config({
    general = { col = { active_border = t.focus, inactive_border = t.unfocus } },
    group = { col = { border_active = t.focus, border_inactive = t.unfocus },
      groupbar = { col = { active = t.tab, inactive = t.tab_rest }, text_color = t.text } },
    misc = { background_color = t.ground },
    decoration = { shadow = t.shadow },
  })
  -- A window that asks for attention (its tag is set below).
  if asking then asking:set_enabled(false) end
  asking = hl.window_rule({ match = { tag = "asks" }, border_color = t.urgent .. " " .. t.urgent })
  -- Unfocused windows have a fainter shadow, as on xmonad. Its size is the same, as
  -- Hyprland has only one for both.
  local colour, opacity = t.shadow.color:match("^rgba%((%x%x%x%x%x%x)(%x%x)%)$")
  hl.config({
    decoration = { shadow = { color_inactive = ("rgba(%s%02x)"):format(colour, math.floor(tonumber(opacity, 16) * 0.6 + 0.5)) } },
  })
end
do
  local file = kept("xw/theme")
  xw_theme(file and file:read("l") or "dark")
  if file then file:close() end
  -- The accent on the border from the first picture on, from Watari (watari/src/bridge.rs).
  local border = kept("xw/border")
  local from, to = (border and border:read("l") or ""):match("^(%x%x%x%x%x%x) (%x%x%x%x%x%x)$")
  if border then border:close() end
  if from then
    local both = { colors = { "rgba(" .. from .. "ff)", "rgba(" .. to .. "ff)" }, angle = 45 }
    hl.config({ general = { col = { active_border = both } }, group = { col = { border_active = both } } })
  end
  -- The background while you come from another desktop: the main colour of its last picture,
  -- until that picture covers the screen (watari/src/hold.rs). After that the wallpaper does.
  local ground = (os.getenv("WATARI_GROUND") or ""):match("^%x%x%x%x%x%x$")
  if ground then hl.config({ misc = { background_color = "rgba(" .. ground .. "ff)" } }) end
end

-- Everything moves on springs, the same ones as the windows in xmonad and niri.
-- seseragi/build writes from here
hl.curve("flow", { type = "spring", mass = 1, stiffness = 223.5, damping = 25.72 }) -- tile
hl.curve("drop", { type = "spring", mass = 1, stiffness = 239.8, damping = 25.58 }) -- open
hl.curve("calm", { type = "spring", mass = 1, stiffness = 172.7, damping = 26.28 }) -- fade
-- to here
for leaf, with in pairs({
  windows = { spring = "flow" }, windowsIn = { spring = "drop", style = "popin 88%" }, windowsOut = { spring = "flow", style = "popin 90%" }, -- the spring of the windows that move into its place
  border = { spring = "calm" }, fade = { spring = "calm" }, layers = { spring = "flow", style = "fade" },
  workspaces = { spring = "flow", style = "slidevert" }, specialWorkspace = { spring = "calm", style = "fade" },
}) do
  with.leaf, with.enabled, with.speed = leaf, true, 1
  hl.animation(with)
end

-- Watari puts windows in order on workspaces out of sight, and goes to each and back for that, all in one step
-- (watari/src/put/hypr.rs). Nobody went anywhere, so nothing slides: without this the workspace you are on would
-- fly out and in again.
do
  local back
  local function slides(on)
    hl.animation({ leaf = "workspaces", enabled = on, speed = 1, spring = "flow", style = "slidevert" })
  end
  function xw_swift()
    slides(false)
    if back then back:set_enabled(false) end
    back = hl.timer(function() back = nil; slides(true) end, { timeout = 200, type = "oneshot" })
  end
end

-- Less motion: Watari calls this on a change, and saves the choice in a file for the start (watari/src/calm.rs).
function xw_calm(on) hl.config({ animations = { enabled = not on } }) end
do
  local file = kept("xw/calm")
  xw_calm(file ~= nil and file:read("l") == "on")
  if file then file:close() end
end

-- Hyprland zooms in on a new screen: five frames show its middle at twice the size,
-- whatever the settings, and then it zooms out. The still picture of the last desktop
-- lies over that and must not move. So the zoom out has no animation, and still.frag
-- undoes the zoom in those first frames. The shader costs a little on every frame, so it
-- is removed afterwards: after thirty ticks of a timer and not after a fixed time, since
-- a slow machine may still be drawing them.
hl.animation({ leaf = "monitorAdded", enabled = false })
local settling
hl.on("monitor.added", function()
  hl.config({ decoration = { screen_shader = "still.frag" } })
  if settling then settling:set_enabled(false) end
  local turns = 0
  settling = hl.timer(function()
    turns = turns + 1
    if turns < 30 then return end
    settling:set_enabled(false)
    hl.config({ decoration = { screen_shader = "" } })
  end, { timeout = 50, type = "repeat" })
end)

-- Small by nature, so they float, as on xmonad (Custom/MyManagement.hs). What has a parent or a
-- fixed size Hyprland lets float by itself.
hl.window_rule({ match = { class = "xdg-desktop-portal.*|\\.?blueman-.*|com\\.gabm\\.satty|(org\\.pulseaudio\\.)?pavucontrol|nm-connection-editor|org\\.gnome\\.(Calculator|FileRoller)" },
  float = true, center = true })
hl.window_rule({ match = { class = "quick\\.commands" }, float = true, center = true, size = { "monitor_w * 0.6", "monitor_h * 0.5" } })
-- A film that a browser shows in a small window: in the lower right corner, on every workspace, and
-- you go on typing where you were.
hl.window_rule({ match = { title = "Picture[- ]in[- ][Pp]icture" }, float = true, pin = true, no_initial_focus = true, keep_aspect_ratio = true,
  move = { "monitor_w - window_w - 12", "monitor_h - window_h - 12" } })
hl.window_rule({ match = { class = "gamescope|steam_app_.*|.*\\.exe" }, fullscreen = true })
-- Utakata is as high as its note, up to 580. Its upper edge is where it would be in the middle with
-- that height, below the bar, and stays there.
hl.window_rule({ match = { class = "utakata" }, float = true, animation = "slide top",
  move = { "(monitor_w - window_w) / 2", "max(50, (monitor_h - max(580, window_h)) / 2 + 20)" } })
-- Hyprland does not follow a floating window that changes its height. So Utakata says the height in its
-- tag: "flows 412" on the way, one for each frame, and "rests 480" at the end. It moves by itself, so
-- no spring of ours may follow it on the way.
hl.window_rule({ match = { class = "utakata", xdg_tag = "flows .*" }, no_anim = true })
do
  local last = {}
  hl.on("window.update_rules", function(w)
    if not w or w.class ~= "utakata" or w.xdg_tag == last[w.address] then return end
    last[w.address] = w.xdg_tag
    local high = tonumber((w.xdg_tag or ""):match("^%l+ (%d+)$"))
    if not high or not w.floating or high == w.size.y then return end
    -- It resizes round the middle, and rounds: so back to where the upper edge was.
    local it, x, y = "address:" .. w.address, w.at.x, w.at.y
    hl.dispatch(hl.dsp.window.resize({ x = w.size.x, y = high, window = it }))
    hl.dispatch(hl.dsp.window.move({ x = x, y = y, window = it }))
  end)
  hl.on("window.close", function(w) if w then last[w.address] = nil end end)
end
hl.layer_rule({ match = { namespace = "island.*" }, no_anim = true })
require("curtain")
require("quiet")
require("pointer")

local d, run = hl.dsp, hl.dsp.exec_cmd
local function ui(words) return run("watari ui " .. words) end

-- The layouts, in the order Super+Space takes them, as in xmonad: Tall, BSP, Tabs.
local cycle = { "master", "dwindle", "monocle" }
local chosen, rules = {}, {}
local function here() return hl.get_active_workspace() end
-- Watari also calls this after a crossing, with the layout a workspace had here before (watari/src/put.rs).
function watari_layout(key, name)
  if rules[key] then rules[key]:set_enabled(false) end
  rules[key] = hl.workspace_rule({ workspace = key, layout = name })
  chosen[key] = name
end
local function set_layout(ws, name)
  watari_layout(ws.name, name)
  hl.exec_cmd("watari ui layout " .. name)
end
local function layout_next()
  local ws = here()
  if not ws then return end
  local now = chosen[ws.name] or ws.tiled_layout or cycle[1]
  local at = 0
  for i, name in ipairs(cycle) do if name == now then at = i end end
  set_layout(ws, cycle[at % #cycle + 1])
end
local function layout_reset()
  local ws = here()
  if not ws then return end
  set_layout(ws, cycle[1])
  -- The sizes too: the main window has the share it began with. The layout before it does not know this word, and
  -- Hyprland would say so in a box over the windows: it is told once the new one is there.
  local function share()
    local now = here()
    if now and now.tiled_layout == "master" then hl.dispatch(d.layout("mfact exact " .. hl.get_config("master.mfact"))) end
  end
  if ws.tiled_layout == "master" then share() else hl.timer(share, { timeout = 1, type = "oneshot" }) end
end

-- The main window is the master in Tall, and the oldest tiled window elsewhere.
local function main_window(ws)
  for _, w in ipairs(hl.get_workspace_windows(ws.name)) do
    if not w.floating and not w.hidden then return w end
  end
end
local function main_focus()
  local ws = here()
  if not ws then return end
  if ws.tiled_layout == "master" then return hl.dispatch(d.layout("focusmaster master")) end
  local w = main_window(ws)
  if w then hl.dispatch(d.focus({ window = "address:" .. w.address })) end
end
local function main_swap()
  local ws = here()
  if not ws then return end
  if ws.tiled_layout == "master" then return hl.dispatch(d.layout("swapwithmaster")) end
  local w, me = main_window(ws), hl.get_active_window()
  if w and me and w.address ~= me.address then hl.dispatch(d.window.swap({ target = "address:" .. w.address })) end
end

-- With the next tile, or the one before, as they lie: from left to right, then down. Hyprland's own
-- `next` goes by age, and also takes a floating window, which then lies in the tiles while this one floats.
local function swap_by(step)
  return function()
    local ws, me = here(), hl.get_active_window()
    if not ws or not me or me.floating then return end
    local tiles, at = {}, nil
    for age, w in ipairs(hl.get_workspace_windows(ws.name)) do
      if not w.floating and not w.hidden then tiles[#tiles + 1] = { address = w.address, w.at.x, w.at.y, age } end
    end
    table.sort(tiles, function(a, b)
      for i = 1, 3 do if a[i] ~= b[i] then return a[i] < b[i] end end
      return false
    end)
    for i, w in ipairs(tiles) do if w.address == me.address then at = i end end
    if at and #tiles > 1 then hl.dispatch(d.window.swap({ target = "address:" .. tiles[(at - 1 + step) % #tiles + 1].address })) end
  end
end

local function close_workspace()
  local ws = here()
  if not ws then return end
  for _, w in ipairs(hl.get_workspace_windows(ws.name)) do hl.dispatch(d.window.close({ window = "address:" .. w.address })) end
end

-- A tab that is left alone is a window like any other again, without a tab bar.
local function lone_tabs()
  for _, w in ipairs(hl.get_windows()) do
    if w.group and w.group.size == 1 then hl.dispatch(d.group.toggle({ window = "address:" .. w.address })) end
  end
end
local function ungroup()
  hl.dispatch(d.window.move({ out_of_group = true }))
  lone_tabs()
end
hl.on("window.close", function(w) if w and w.group then hl.timer(lone_tabs, { timeout = 1, type = "oneshot" }) end end)

-- Tabs with a neighbour, as with xmonad's sublayouts: the neighbour becomes a group
-- if it is not one yet, and this window joins it.
local sides = { l = "left", r = "right", u = "up", d = "down" }
local function group_with(side)
  return function()
    local me = hl.get_active_window()
    if not me then return end
    hl.dispatch(d.focus({ direction = sides[side] }))
    local them = hl.get_active_window()
    if not them or them.address == me.address then return end
    if not them.group then hl.dispatch(d.group.toggle()) end
    hl.dispatch(d.focus({ window = "address:" .. me.address }))
    hl.dispatch(d.window.move({ into_group = side }))
    lone_tabs()
  end
end

-- On a special workspace, as scratchpads are.
local function apart(w) return not w.workspace or w.workspace.special end
local function go_to(w) hl.dispatch(d.focus({ window = "address:" .. w.address })) end

-- Super+;: the window used before this one. Hyprland's own `last` finds none from an
-- empty workspace, and brings up hidden scratchpads.
local function last_focus()
  local me, best = hl.get_active_window(), nil
  for _, w in ipairs(hl.get_windows()) do
    if not apart(w) and not (me and w.address == me.address) and (not best or w.focus_history_id < best.focus_history_id) then best = w end
  end
  if best then go_to(best) end
end

-- Super+': the window that asked for attention last and has not had the focus since.
-- Hyprland also counts a scratchpad that opens hidden, so those are left out.
-- It has the tag "asks" until then: for the island, which marks its workspace (watari/src/wm/hypr.rs),
-- and for the colour of its border (xw_theme).
local asked = {}
local function answered(address)
  for i = #asked, 1, -1 do if asked[i] == address then
    table.remove(asked, i)
    hl.dispatch(d.window.tag({ tag = "-asks", window = "address:" .. address }))
  end end
end
hl.on("window.urgent", function(w)
  answered(w.address)
  table.insert(asked, 1, w.address)
  hl.dispatch(d.window.tag({ tag = "+asks", window = "address:" .. w.address }))
end)
hl.on("window.active", function(w) if w then answered(w.address) end end)
local function urgent_focus()
  local there = {}
  for _, w in ipairs(hl.get_windows()) do if not apart(w) then there[w.address] = w end end
  for _, address in ipairs(asked) do if there[address] then return go_to(there[address]) end end
end

-- Every key is in keys.lua, written by keys/build from keys/keys.toml.
-- Digits are bound by key code, code:10 to code:19. On a French keyboard, for example, one of
-- these keys also types "-", which we bind as well, and Hyprland would run both. There the
-- digit wins. Watari finds out which characters are on those keys (watari/src/keyboard.rs).
local on_place, place = {}, 10
for sign in (os.getenv("WATARI_DIGITS") or ""):gmatch("%S+") do on_place[sign], place = place, place + 1 end
local bound, signs = {}, {}
local function bind(keys, what, with)
  local mods, sign = keys:match("^(.-)(%S+)$")
  if on_place[sign] then signs[#signs + 1] = { mods .. "code:" .. on_place[sign], keys, what, with } return end
  bound[keys] = true
  hl.bind(keys, what, with)
end
local function bind_signs()
  for _, s in ipairs(signs) do if not bound[s[1]] then hl.bind(s[2], s[3], s[4]) end end
  signs = {}
end
-- What only one layout knows does nothing in the others. Hyprland would say so in a box over the windows.
local only = { addmaster = "master", removemaster = "master", swapsplit = "dwindle", togglesplit = "dwindle" }
local keyed = setmetatable({ layout = function(word)
  return function()
    local ws = here()
    if ws and (not only[word] or ws.tiled_layout == only[word]) then hl.dispatch(d.layout(word)) end
  end
end }, { __index = d })
local names = {
  bind = bind, d = keyed, run = run, ui = ui, close_workspace = close_workspace, main_focus = main_focus,
  main_swap = main_swap, swap_by = swap_by, layout_next = layout_next, layout_reset = layout_reset, group_with = group_with, ungroup = ungroup,
  last_focus = last_focus, urgent_focus = urgent_focus,
}
require("keys")(names)
bind_signs()
hl.bind("SUPER + mouse:272", d.window.drag(), { mouse = true })
hl.bind("SUPER + mouse:273", d.window.resize(), { mouse = true })
require("lid")
hl.gesture({ fingers = 3, direction = "vertical", action = "workspace" })

-- Another desktop, live on a special workspace over this one. While it is shown it gets
-- every key except Super+Shift+Escape, which hides it.
hl.define_submap("passthrough", function()
  hl.bind("SUPER + SHIFT + Escape", function()
    hl.dispatch(d.workspace.toggle_special("watari"))
    hl.dispatch(d.submap("reset"))
  end)
end)
function watari_show(name, class)
  local there = #hl.get_windows({ class = class }) > 0
  if not there then
    hl.dispatch(d.exec_cmd("watari live " .. name, { workspace = "special:watari silent", fullscreen = true }))
  end
  hl.dispatch(d.workspace.toggle_special("watari"))
  local shown = hl.get_active_special_workspace() ~= nil
  hl.dispatch(d.submap(shown and "passthrough" or "reset"))
end
hl.on("window.destroy", function()
  if hl.get_current_submap() == "passthrough" and hl.get_active_special_workspace() == nil then hl.dispatch(d.submap("reset")) end
end)

-- Your own: the keys that keys/build --own wrote from ~/.config/keys/own.toml, and own.lua
-- next to this file. A mistake in them is shown on the screen, and everything above still works.
local function yours(file, with)
  local there = io.open(file)
  if not there then return end
  there:close()
  local fine, why = pcall(function()
    local made = dofile(file)
    if with then made(with); bind_signs() end
  end)
  if not fine then
    hl.notification.create({ text = "A mistake in your own settings. The rest works. " .. tostring(why), duration = 20000, icon = "error" })
    print("own settings: " .. tostring(why))
  end
end
yours(os.getenv("HOME") .. "/.config/keys/hyprland.lua", names)
yours(os.getenv("HOME") .. "/.config/hypr/own.lua")
