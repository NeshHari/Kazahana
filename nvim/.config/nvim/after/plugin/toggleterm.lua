-- luacheck: globals vim
require("toggleterm").setup({
    open_mapping = [[<c-\>]],
    size = 25,
    shell = "fish",
})

local lazygit
vim.keymap.set("n", "<leader>lg", function()
    if vim.fn.executable("lazygit") == 0 then
        vim.notify("lazygit is not installed.")
        return
    end
    lazygit = lazygit or require("toggleterm.terminal").Terminal:new({ cmd = "lazygit", hidden = true })
    lazygit:toggle()
end, { silent = true, desc = "lazygit" })
