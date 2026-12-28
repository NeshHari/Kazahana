-- luacheck: globals vim
local ok_notify, notify = pcall(require, "notify")
if not ok_notify then
	return
end

notify.setup({
	stages = "fade_in_slide_out",
	timeout = 2000,
	-- The colour that notices fade into. A function, because the theme can change.
	background_colour = function() return require("catppuccin.palettes").get_palette().base end,
})

vim.notify = notify
