-- luacheck: globals vim
-- The vault is $OBSIDIAN_VAULT, or else the first one in ~/obsidian.
local vault = vim.env.OBSIDIAN_VAULT
if not vault or vault == "" then
	local settings = vim.fn.glob("~/obsidian/*/.obsidian", false, true)[1]
	vault = settings and vim.fn.fnamemodify(settings, ":h") or ""
end
vault = vim.fn.expand(vault)
-- obsidian.nvim fails with an error if there is no vault.
if vim.fn.isdirectory(vault) == 0 then
	return
end

require("obsidian").setup({
	dir = vault,
	completion = {
		nvim_cmp = true,
	},
})
