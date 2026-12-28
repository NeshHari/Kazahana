-- luacheck: globals vim

-- A window that was narrow for a moment stays scrolled sideways, and the first letters of every line are missing.
-- So it begins at the left again whenever its size changes; Neovim itself scrolls as far as the cursor needs.
vim.api.nvim_create_autocmd("WinResized", {
	callback = function()
		for _, win in ipairs(vim.v.event.windows) do
			vim.api.nvim_win_call(win, function()
				vim.fn.winrestview({ leftcol = 0 })
			end)
		end
	end,
})
