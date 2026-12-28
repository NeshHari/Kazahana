-- luacheck: globals vim

require("nvim-tree").setup({
	sort = { sorter = "case_sensitive" },
	view = {
		width = 30,
	},
	on_attach = function(bufnr)
		local api = require("nvim-tree.api")
		api.config.mappings.default_on_attach(bufnr)
		vim.keymap.set("n", "u", api.tree.change_root_to_parent, { buffer = bufnr, silent = true, nowait = true, desc = "nvim-tree: Up" })
	end,
	renderer = {
		group_empty = true,
	},
	filters = {
		dotfiles = true,
	},
})

local keys = vim.keymap.set
local opts = { silent = true }

-- This replaces nvim's <C-t>, back from a definition. <C-o> goes back too.
keys("n", "<C-t>", ":NvimTreeToggle<CR>", opts)
