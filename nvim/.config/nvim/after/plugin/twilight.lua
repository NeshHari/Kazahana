-- luacheck: globals vim
-- Dim towards the theme's background. twilight cannot read it from the window, which is transparent.
local function ground()
	require("twilight").setup({ dimming = { term_bg = require("catppuccin.palettes").get_palette().base } })
end
ground()
vim.api.nvim_create_autocmd("ColorScheme", { callback = ground })
