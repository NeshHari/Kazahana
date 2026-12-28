-- luacheck: globals vim
local key = vim.keymap

vim.g.mapleader = " "

-- Move the selected lines. :join and :help still do what J and K did.
key.set("v", "J", ":m '>+1<CR>gv=gv")
key.set("v", "K", ":m '<-2<CR>gv=gv")

-- Paste over the selection without yanking it.
key.set("x", "<leader>p", [["_dP]])

key.set("n", "<leader>fo", vim.lsp.buf.format)

key.set("n", "<leader>gt", "<cmd>bnext<CR>")
key.set("n", "<leader>gT", "<cmd>bprev<CR>")

key.set("n", "<leader>hs", "<cmd>split<CR>")
key.set("n", "<leader>vs", "<cmd>vsplit<CR>")
key.set("n", "<leader>cs", "<cmd>close<CR>")

-- j and k move by screen lines in wrapped text, but with a count by real lines, to match
-- the relative numbers.
key.set({ "n", "v" }, "j", "v:count ? 'j' : 'gj'", { expr = true })
key.set({ "n", "v" }, "k", "v:count ? 'k' : 'gk'", { expr = true })
