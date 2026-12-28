-- luacheck: globals vim
local builtin = require("telescope.builtin")
local trouble = require("trouble.sources.telescope")
local telescope = require("telescope")

telescope.setup({
	defaults = {
		previewer = true,
		mappings = {
			i = { ["<c-t>"] = trouble.open },
			n = { ["<c-t>"] = trouble.open },
		},
	},
	extensions = {
		fzf = {
			fuzzy = true,
			override_generic_sorter = true,
			override_file_sorter = true,
			case_mode = "smart_case",
		},
		zoxide = {
			prompt_title = "[ Whatcha lookin' 4? ]",
			mappings = {
				["<C-b>"] = {
					keepinsert = true,
					action = function(selection)
						telescope.extensions.file_browser.file_browser({ cwd = selection.path })
					end,
				},
			},
		},
		file_browser = { hijack_netrw = true },
	},
})

-- Only there if make and a compiler are installed. Without it telescope uses its own sorter.
pcall(telescope.load_extension, "fzf")
telescope.load_extension("zoxide")
telescope.load_extension("file_browser")

local keymap = vim.keymap.set

keymap("n", "<leader>ff", builtin.find_files, {})
keymap("n", "<leader>fw", builtin.live_grep, {})
keymap("n", "<leader>fb", telescope.extensions.file_browser.file_browser)
keymap("n", "<leader>fh", builtin.help_tags, {})
keymap("n", "<leader>bf", builtin.buffers, {})
keymap("n", "<leader>di", "<cmd>Telescope diagnostics<CR>", {})
keymap("n", "<leader>cd", telescope.extensions.zoxide.list)
keymap("n", "<leader>hi", telescope.extensions.notify.notify)
