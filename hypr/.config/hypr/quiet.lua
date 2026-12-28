-- While windows come back from another desktop they open without the keyboard, so that you go on typing
-- in the window you were in. Watari says which programs, and "" once all are there (watari/src/put.rs).
local rule
function watari_quiet(apps)
  if rule then rule:set_enabled(false); rule = nil end
  if apps ~= "" then rule = hl.window_rule({ match = { class = apps }, no_initial_focus = true }) end
end
-- The next window of a program opens on this workspace, unseen, instead of on yours ("" for yours): Watari says so
-- just before it starts one. If several are on their way they take their turns: should they come in another order,
-- they are sent on from there, unseen as well. After a few seconds nothing of this holds any more.
local heads, turn = {}, {}
-- A window out of sight is given no frames, and Ghostty starts what is to run in it only once it has drawn one. Watari
-- would wait for that, and end what nobody took up after two minutes: so such a window gets frames for a while.
hl.window_rule({ match = { tag = "arrives" }, render_unfocused = true })
local function arrives(w)
  local at = "address:" .. w.address
  hl.dispatch(hl.dsp.window.tag({ tag = "+arrives", window = at }))
  hl.timer(function()
    if hl.get_window(at) then hl.dispatch(hl.dsp.window.tag({ tag = "-arrives", window = at })) end
  end, { timeout = 10000, type = "oneshot" })
end
-- With a reload the timers are gone, and what was under way begins anew: or a window kept its frames for good.
hl.on("config.reloaded", function()
  for _, w in ipairs(hl.get_windows()) do
    for _, tag in pairs(type(w.tags) == "table" and w.tags or { w.tags }) do if tag == "arrives" then arrives(w) end end
  end
end)
local function next_one(app)
  if turn[app] then turn[app]:set_enabled(false); turn[app] = nil end
  local to = heads[app] and heads[app][1]
  if not to then heads[app] = nil
  elseif to ~= "" then turn[app] = hl.window_rule({ match = { class = "(" .. app .. ")" }, workspace = to .. " silent", render_unfocused = true }) end
end
function watari_heads(app, workspace)
  local all = heads[app] or {}
  heads[app], all.last = all, (all.last or 0) + 1
  all[#all + 1] = workspace
  if #all == 1 then next_one(app) end
  local mine = all.last
  hl.timer(function() if heads[app] == all and all.last == mine then heads[app] = nil; next_one(app) end end, { timeout = 6000, type = "oneshot" })
end
hl.on("window.open", function(w)
  local app = w and w.class and w.class:gsub("[^%w_-]", ".")
  if not app or not heads[app] then return end
  if heads[app][1] ~= "" then arrives(w) end
  table.remove(heads[app], 1); next_one(app)
end)
-- The first one is the window you were in. Nothing else has the keyboard then.
hl.on("window.open", function(w)
  if rule and w and not hl.get_active_window() then hl.dispatch(hl.dsp.focus({ window = "address:" .. w.address })) end
end)
