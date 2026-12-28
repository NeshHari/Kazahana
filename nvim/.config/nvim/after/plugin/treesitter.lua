-- luacheck: globals vim

-- nvim does the highlighting itself; the plugin only installs parsers, for which it needs
-- tree-sitter-cli and a compiler. Without those, nvim's bundled parsers are used.
if vim.fn.executable("tree-sitter") == 1 and vim.fn.executable("cc") == 1 then
	require("nvim-treesitter").install({ "c", "lua", "rust", "vimdoc", "javascript", "python", "haskell", "markdown", "markdown_inline" })
end
vim.api.nvim_create_autocmd("FileType", {
	callback = function(args)
		-- Not every filetype has a parser.
		pcall(vim.treesitter.start, args.buf)
	end,
})

require("nvim-treesitter-textobjects").setup({
	select = {
		lookahead = true,
		selection_modes = {
			["@parameter.outer"] = "v", -- charwise
			["@function.outer"] = "V", -- linewise
			["@class.outer"] = "<c-v>", -- blockwise
		},
		include_surrounding_whitespace = true,
	},
})
for keys, what in pairs({ af = "@function.outer", ["if"] = "@function.inner", ac = "@class.outer", ic = "@class.inner" }) do
	vim.keymap.set({ "x", "o" }, keys, function()
		require("nvim-treesitter-textobjects.select").select_textobject(what, "textobjects")
	end, { desc = "Select " .. what })
end

require("treesitter-context").setup({
	enable = true,
})
