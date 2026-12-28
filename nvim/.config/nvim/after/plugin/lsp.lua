-- luacheck: globals vim

local opts = { silent = true }
local key = vim.keymap.set

local ok_mason, mason = pcall(require, "mason")
if not ok_mason then
	return
end

mason.setup()

local ok_masonlspconf, masonlspconf = pcall(require, "mason-lspconfig")
if not ok_masonlspconf then
	return
end

-- The language servers, and the programs each needs to install and run.
local lsp_services = {
	bashls = { "npm" },
	hls = { "ghcup" },
	jdtls = { "java", "python3" },
	marksman = {},
	lua_ls = {},
	pyright = { "python3", "npm" },
}

local ok_sig, lspsig = pcall(require, "lsp_signature")
if not ok_sig then
	return
end

lspsig.setup({
	bind = false,
	handler_opts = {
		border = "rounded",
	},
})

local on_attach = function(args)
	local bufnr = args.buf
	local bufopts = { silent = true, buffer = bufnr }
	key("n", "<C-k>", vim.lsp.buf.signature_help, bufopts)
	key("n", "<leader>wa", vim.lsp.buf.add_workspace_folder, bufopts)
	key("n", "<leader>wr", vim.lsp.buf.remove_workspace_folder, bufopts)
	key("n", "<leader>wl", function()
		print(vim.inspect(vim.lsp.buf.list_workspace_folders()))
	end, bufopts)
	lspsig.on_attach({}, bufnr)
end
vim.api.nvim_create_autocmd("LspAttach", { callback = on_attach })

vim.lsp.config("*", { capabilities = require("cmp_nvim_lsp").default_capabilities() })
vim.lsp.config("lua_ls", { settings = { Lua = { diagnostics = { globals = { "vim" } } } } })
-- Mason enables the servers it has installed. Those from the system are enabled here,
-- and missing ones are installed quietly.
masonlspconf.setup()
local missing = {}
for name, needs in pairs(lsp_services) do
	local cmd = vim.lsp.config[name].cmd
	if vim.fn.executable(type(cmd) == "table" and cmd[1] or name) == 1 then
		vim.lsp.enable(name)
	elseif vim.iter(needs):all(function(program) return vim.fn.executable(program) == 1 end) then
		table.insert(missing, name)
	end
end
if #missing > 0 then
	local registry = require("mason-registry")
	registry.refresh(vim.schedule_wrap(function()
		local packages = masonlspconf.get_mappings().lspconfig_to_package
		for _, name in ipairs(missing) do
			local ok, package = pcall(registry.get_package, packages[name])
			if ok and not package:is_installed() and not package:is_installing() then
				package:install()
			end
		end
	end))
end

local lspkind = require("lspkind")

local ok_cmp, cmp = pcall(require, "cmp")
if not ok_cmp then
	return
end

cmp.setup({
	snippet = {
		expand = function(args)
			require("luasnip").lsp_expand(args.body)
		end,
	},
	window = {
		completion = cmp.config.window.bordered(),
		documentation = cmp.config.window.bordered(),
	},
	mapping = cmp.mapping.preset.insert({
		["<C-b>"] = cmp.mapping.scroll_docs(-4),
		["<C-f>"] = cmp.mapping.scroll_docs(4),
		["<C-Space>"] = cmp.mapping.complete(),
		["<C-e>"] = cmp.mapping.abort(),
		["<CR>"] = cmp.mapping.confirm({ select = true }),
	}),
	sources = cmp.config.sources({
		{ name = "nvim_lsp" },
		{ name = "luasnip" },
		{ name = "buffer" },
		{ name = "obsidian" },
	}),
	formatting = {
		format = lspkind.cmp_format({
			mode = "symbol",
			maxwidth = 50,
			ellipsis_char = "...",
		}),
	},
})

local ok_saga, saga = pcall(require, "lspsaga")
if not ok_saga then
	return
end

saga.setup({
	ui = {
		colors = require("catppuccin.groups.integrations.lsp_saga").custom_colors(),
		kind = require("catppuccin.groups.integrations.lsp_saga").custom_kind(),
	},
})

-- These replace keys of nvim: gh (select mode), gd (first use in the file) and gp (put, cursor after
-- it). gr waits a moment, because nvim's own grn, gra and grr begin with it.
key("n", "gh", "<cmd>Lspsaga finder<CR>")
key({ "n", "v" }, "<leader>ca", "<cmd>Lspsaga code_action<CR>")
key("n", "gr", "<cmd>Lspsaga rename<CR>")
key("n", "gd", "<cmd>Lspsaga goto_definition<CR>")
key("n", "gp", "<cmd>Lspsaga peek_definition<CR>")
key("n", "<leader>sl", "<cmd>Lspsaga show_line_diagnostics<CR>")
key("n", "<leader>sc", "<cmd>Lspsaga show_cursor_diagnostics<CR>")
key("n", "<leader>sb", "<cmd>Lspsaga show_buf_diagnostics<CR>")
key("n", "[e", "<cmd>Lspsaga diagnostic_jump_prev<CR>")
key("n", "]e", "<cmd>Lspsaga diagnostic_jump_next<CR>")
key("n", "[E", function()
	require("lspsaga.diagnostic"):goto_prev({ severity = vim.diagnostic.severity.ERROR })
end)
key("n", "]E", function()
	require("lspsaga.diagnostic"):goto_next({ severity = vim.diagnostic.severity.ERROR })
end)
key("n", "<leader>o", "<cmd>Lspsaga outline<CR>")
key("n", "<leader>k", "<cmd>Lspsaga hover_doc<CR>")
key("n", "<leader>K", "<cmd>Lspsaga hover_doc ++keep<CR>")
key("n", "<leader>ci", "<cmd>Lspsaga incoming_calls<CR>")
key("n", "<leader>co", "<cmd>Lspsaga outgoing_calls<CR>")

local ok_trouble, trouble = pcall(require, "trouble")
if not ok_trouble then
	return
end

trouble.setup()

key("n", "<leader>xx", "<cmd>Trouble diagnostics toggle<cr>", opts)
key("n", "<leader>xw", "<cmd>Trouble diagnostics toggle<cr>", opts)
key("n", "<leader>xd", "<cmd>Trouble diagnostics toggle filter.buf=0<cr>", opts)
key("n", "<leader>xl", "<cmd>Trouble loclist toggle<cr>", opts)
key("n", "<leader>xq", "<cmd>Trouble qflist toggle<cr>", opts)
key("n", "<leader>gr", "<cmd>Trouble lsp_references toggle<cr>", opts)
