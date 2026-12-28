local null_ls = require("null-ls")

local formatting = null_ls.builtins.formatting
local diagnostics = null_ls.builtins.diagnostics
local completion = null_ls.builtins.completion

-- Only those that are installed: a missing one would complain at every file. Mason has them.
local function there(source)
	local program = source._opts.command
	return source.with({ condition = function() return vim.fn.executable(program) == 1 end })
end

null_ls.setup({
	sources = {
		there(formatting.stylua),
		there(formatting.shfmt),
		there(formatting.prettierd),
		there(formatting.black),
		there(diagnostics.markdownlint),
		completion.spell,
	},
})
