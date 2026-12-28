-- luacheck: globals vim
local function has(program) return vim.fn.executable(program) == 1 end

return {
	"nvim-tree/nvim-web-devicons",
	"nvim-tree/nvim-tree.lua",

	{ "catppuccin/nvim", name = "catppuccin" },
	"akinsho/bufferline.nvim",

	"goolord/alpha-nvim",

	{ "nvim-telescope/telescope.nvim", dependencies = { "nvim-lua/plenary.nvim" } },
	"nvim-telescope/telescope-file-browser.nvim",
	{ "nvim-telescope/telescope-fzf-native.nvim", build = "make", enabled = has("make") and has("cc") },
	"jvgrootveld/telescope-zoxide",

	-- main, because master does not work with nvim 0.12
	{ "nvim-treesitter/nvim-treesitter", branch = "main", build = ":TSUpdate" },
	"nvim-treesitter/nvim-treesitter-context",
	{ "nvim-treesitter/nvim-treesitter-textobjects", branch = "main" },

	"ThePrimeagen/harpoon",

	"mbbill/undotree",

	-- LSP: nvim starts the servers itself, nvim-lspconfig knows the command for each
	"neovim/nvim-lspconfig",
	"mason-org/mason.nvim",
	"mason-org/mason-lspconfig.nvim",
	-- Autocompletion
	"hrsh7th/nvim-cmp",
	"hrsh7th/cmp-buffer",
	"hrsh7th/cmp-path",
	"saadparwaiz1/cmp_luasnip",
	"hrsh7th/cmp-nvim-lsp",
	"hrsh7th/cmp-nvim-lua",
	-- Snippets
	"L3MON4D3/LuaSnip",
	"rafamadriz/friendly-snippets",

	"onsails/lspkind-nvim",

	{ "glepnir/lspsaga.nvim", event = "BufRead" },
	{ "folke/trouble.nvim", dependencies = "nvim-tree/nvim-web-devicons" },

	"ray-x/lsp_signature.nvim",

	-- the maintained null-ls, still under that name
	"nvimtools/none-ls.nvim",

	"lukas-reineke/indent-blankline.nvim",

	"numToStr/Comment.nvim",

	{ url = "https://codeberg.org/andyg/leap.nvim" },

	"windwp/nvim-autopairs",

	"folke/twilight.nvim",

	"folke/zen-mode.nvim",

	"nvim-lualine/lualine.nvim",

	"lewis6991/gitsigns.nvim",

	"sindrets/diffview.nvim",

	"akinsho/toggleterm.nvim",

	"kylechui/nvim-surround",

	"epwalsh/obsidian.nvim",

	{ "folke/noice.nvim", dependencies = { "MunifTanjim/nui.nvim", "rcarriga/nvim-notify" } },

	{
		"iamcco/markdown-preview.nvim",
		ft = "markdown",
		-- The plugin's install script, given its last release. The usual mkdp#util#install() does not exist
		-- until the plugin is loaded.
		build = "app/install.sh v0.0.10",
	},

	-- Useless without an account, and it downloads its server with npx. So it only
	-- starts by itself after ":Copilot setup".
	{ "github/copilot.vim", cmd = "Copilot", lazy = vim.fn.isdirectory(vim.fn.expand("~/.config/github-copilot")) == 0 },

	"folke/which-key.nvim",

	-- the maintained fork: norcalli's calls functions that nvim has removed
	{ "catgoose/nvim-colorizer.lua", name = "colorizer" },
}
