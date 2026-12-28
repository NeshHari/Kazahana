-- Dots for the indentation, each level in its own colour (from catppuccin).
local steps = { "RainbowViolet", "RainbowBlue", "RainbowOrange", "RainbowCyan", "RainbowRed", "RainbowYellow" }

require("ibl").setup({
	exclude = { filetypes = { "alpha" } },
	indent = { char = "⋅", highlight = steps },
	whitespace = { highlight = steps, remove_blankline_trail = true },
	scope = { enabled = false },
})
