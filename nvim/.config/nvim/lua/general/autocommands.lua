-- luacheck: globals vim

-- Format on save, but only with a server that can. Otherwise every :w complains.
vim.api.nvim_create_autocmd("BufWritePre", {
	callback = function(args)
		if next(vim.lsp.get_clients({ bufnr = args.buf, method = "textDocument/formatting" })) then
			vim.lsp.buf.format({ async = false })
		end
	end,
})

vim.cmd [[autocmd BufRead,BufNewFile *.md setlocal spell]]
