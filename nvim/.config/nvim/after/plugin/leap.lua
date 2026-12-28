-- luacheck: globals vim
-- s and two letters jump there, S backwards, gs into another window. In visual mode and after an
-- operator, x and X stop just before. For nvim's own s use cl, for S cc, for x in visual mode d.
-- S in visual mode belongs to nvim-surround.
for _, map in ipairs({
	{ { "n", "x", "o" }, "s", "<Plug>(leap-forward)" },
	{ { "n", "o" }, "S", "<Plug>(leap-backward)" },
	{ { "x", "o" }, "x", "<Plug>(leap-forward-till)" },
	{ { "x", "o" }, "X", "<Plug>(leap-backward-till)" },
	{ { "n", "x", "o" }, "gs", "<Plug>(leap-from-window)" },
}) do
	vim.keymap.set(map[1], map[2], map[3])
end
