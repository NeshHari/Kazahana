-- luacheck: globals vim

-- Follows "watari theme", also while nvim is open: Latte for light, Mocha for dark.
-- The other themes use Catppuccin's twenty-six names, so they are Catppuccin with other
-- colours, read from the theme file of the island.
local state = (os.getenv("XDG_STATE_HOME") or (os.getenv("HOME") .. "/.local/state")) .. "/xw"
local function first(what)
	local file = io.open(state .. "/" .. what)
	local line = file and file:read("l")
	if file then file:close() end
	return line
end

-- Catppuccin keeps the colours it has worked out in files that all editors share, so that the next one starts quicker. But when
-- the theme changes, every open editor writes them at the same moment, and one that reads a file just emptied by another keeps
-- its old colours. So only the start uses the shared ones; after it each editor has its own.
local files

local function paint()
	local name = first("theme") or "dark"
	-- The accent, the text colour on it, and its companion, as watari wrote them.
	local accent, ink, second = (first("accent") or ""):match("^%S+ (#%x+) (#%x+) ?(#?%x*)$")
	if second == "" then second = accent end
	local light = name:match("light$") ~= nil
	local own, faint = {}, nil
	local config = os.getenv("XDG_CONFIG_HOME") or (os.getenv("HOME") .. "/.config")
	local file = io.open(config .. "/quickshell/island/themes/" .. name .. ".json")
	if file then
		local ok, theme = pcall(vim.json.decode, file:read("a"))
		file:close()
		if ok and type(theme.colours) == "table" then
			-- The hues as they are in the terminal, where all of them can be read.
			own = vim.tbl_extend("force", theme.colours, theme.inTerminal or {})
		end
	end
	-- Line numbers in Catppuccin's own grey, surface1, can hardly be read in any theme.
	faint, own.faint = own.faint, nil
	if name == "dark" or name == "light" then own = {} end
	local mocha = next(own) and not light and own or { base = "#1e1e2e" }
	local latte = next(own) and light and own or {}

	-- The part that writes the files keeps the place it had when it was first loaded.
	package.loaded["catppuccin.lib.compiler"] = nil
	require("catppuccin").setup({
		flavour = light and "latte" or "mocha",
		term_colors = true,
		compile_path = files,
		integrations = {
			cmp = true,
			nvimtree = true,
			telescope = true,
			notify = true,
			leap = true,
			mason = true,
			harpoon = true,
			treesitter = true,
			treesitter_context = true,
			indent_blankline = {
				enabled = true,
				colored_indent_levels = true,
			},
			lsp_saga = true,
			which_key = true,
			markdown = true,
		},
		color_overrides = {
			mocha = mocha,
			latte = latte,
		},
		custom_highlights = accent and function(C)
			-- The accent marks where you are, the companion what comes second. Borders stay neutral.
			local line, fill = { fg = accent }, { fg = ink, bg = accent, bold = true }
			local beside, edge, plain = { fg = second }, { fg = C.surface1 }, { fg = C.text }
			return {
				LineNr = faint and { fg = faint }, CursorLineNr = line, FloatTitle = line, Title = line, PmenuSel = fill,
				TelescopePromptPrefix = line, TelescopeSelectionCaret = line, TelescopeMatching = beside,
				PmenuMatch = beside, WhichKeyGroup = beside,
				-- The tree's root in the accent, folders in the companion, as in yazi and ls.
				NvimTreeRootFolder = { fg = accent, bold = true }, NvimTreeFolderName = beside, NvimTreeFolderIcon = beside,
				NvimTreeOpenedFolderName = beside, NvimTreeEmptyFolderName = beside, NvimTreeSymlinkFolderName = beside,
				-- Catppuccin's popups have blue, lavender and sky edges, which fit no other theme. Only a warning keeps its colour.
				FloatBorder = edge, SagaBorder = edge, NoiceConfirmBorder = edge,
				NoiceCmdlinePopupBorder = edge, NoiceCmdlinePopupBorderSearch = edge,
				NoiceCmdlineIcon = line, NoiceCmdlineIconSearch = line,
				NotifyINFOBorder = edge, NotifyDEBUGBorder = edge, NotifyTRACEBorder = edge,
				NotifyINFOIcon = line, NotifyINFOTitle = line,
				CmpItemAbbrMatch = beside, CmpItemAbbrMatchFuzzy = beside, TelescopeSelection = plain, WhichKeyDesc = plain,
				AlphaHeader = line, AlphaShortcut = beside, AlphaButtons = plain,
			}
		end or nil,
		transparent_background = true,
	})

	vim.o.background = light and "light" or "dark"
	-- By its full name: nvim itself ships a scheme called "catppuccin".
	vim.cmd.colorscheme(light and "catppuccin-latte" or "catppuccin-mocha")
	-- Catppuccin's lualine theme, with the accent for normal mode.
	local ok, lualine = pcall(require, "lualine")
	if ok and accent then
		local bar = require("catppuccin.utils.lualine")(light and "latte" or "mocha")
		bar.normal.a = { fg = ink, bg = accent, gui = "bold" }
		bar.normal.b.fg = second
		-- A window you are not in is grey, not Catppuccin's blue.
		if faint then bar.inactive.a.fg = faint end
		local config = lualine.get_config()
		config.options.theme = bar
		lualine.setup(config)
	end
	return vim.g.colors_name == (light and "catppuccin-latte" or "catppuccin-mocha")
end
local dressed = paint()
files = vim.fn.tempname()
if not dressed then paint() end

-- watari writes the accent in one step, after the theme, so watching that file is enough.
vim.fn.mkdir(state, "p")
local watch = vim.uv.new_fs_event()
local soon = vim.uv.new_timer()
if watch and soon then
	watch:start(state, {}, function(_, what)
		if what == "accent" then soon:start(5, 0, vim.schedule_wrap(paint)) end
	end)
end
