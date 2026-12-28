-- luacheck: globals vim
local dashboard = require("alpha.themes.dashboard")

local meow = {
	"███╗   ███╗███████╗ ██████╗ ██╗    ██╗",
	"████╗ ████║██╔════╝██╔═══██╗██║    ██║",
	"██╔████╔██║█████╗  ██║   ██║██║ █╗ ██║",
	"██║╚██╔╝██║██╔══╝  ██║   ██║██║███╗██║",
	"██║ ╚═╝ ██║███████╗╚██████╔╝╚███╔███╔╝",
	"╚═╝     ╚═╝╚══════╝ ╚═════╝  ╚══╝╚══╝",
}

dashboard.section.header.val = meow

-- The dotfiles repo this config is linked from, or else the config itself.
local config = vim.fn.stdpath("config")
local real = vim.uv.fs_realpath(config .. "/init.lua")
local dotfiles = real and vim.fn.fnamemodify(real, ":h:h:h:h")
if not dotfiles or not vim.uv.fs_stat(dotfiles .. "/setup.sh") then dotfiles = config end

dashboard.section.buttons.val = {
	dashboard.button("SPC f f", "  Find file", ":Telescope find_files hidden=true<CR>"),
	dashboard.button("SPC f b", "  File browser", ":Telescope file_browser<CR>"),
	dashboard.button("SPC f w", "  Find word", ":Telescope live_grep<CR>"),
	dashboard.button("SPC f d", "  Dotfiles", ":cd " .. vim.fn.fnameescape(dotfiles) .. " | Telescope file_browser<CR>"),
	dashboard.button("SPC f h", "  Help", ":Telescope help_tags<CR>"),
	dashboard.button("q", "  Get me outta here", ":qa<CR>"),
}

-- The colours are in catppuccin.lua. alpha's own are those of a type and a keyword in code.
dashboard.section.header.opts.hl = "AlphaHeader"
for _, button in ipairs(dashboard.section.buttons.val) do
	button.opts.hl, button.opts.hl_shortcut = "AlphaButtons", "AlphaShortcut"
end

require("alpha").setup(dashboard.config)
