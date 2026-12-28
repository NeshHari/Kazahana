local ok_noice, noice = pcall(require, "noice")
if not ok_noice then
	return
end

noice.setup({
	-- Hides nvim-treesitter's progress on the first start. Its errors still show.
	routes = { { filter = { event = "msg_show", find = "^%[nvim%-treesitter/install/[%w_]+%]: " }, opts = { skip = true } } },
	lsp = {
		-- Highlight the documentation from language servers, in nvim-cmp too.
		override = {
			["vim.lsp.util.convert_input_to_markdown_lines"] = true,
			["vim.lsp.util.stylize_markdown"] = true,
			["cmp.entry.get_documentation"] = true,
		},
	},
	presets = {
		bottom_search = true,
		command_palette = true, -- the command line with its completions right below
		long_message_to_split = true,
	},
})
