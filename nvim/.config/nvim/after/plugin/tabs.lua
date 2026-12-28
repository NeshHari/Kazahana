-- luacheck: globals vim
-- Has to load after catppuccin.lua, hence the name: earlier it would get Catppuccin's default
-- colours, and a black strip behind the tabs.
require("bufferline").setup {
    highlights = function()
        -- The accent marks the file you are in. Catppuccin's grey for the others, surface1, can hardly be read.
        local function of(name) return vim.api.nvim_get_hl(0, { name = name, link = false }).fg end
        local accent, grey = of("CursorLineNr"), of("LineNr")
        local function hex(n) return n and ("#%06x"):format(n) end
        local mark, quiet = { fg = hex(accent) }, { fg = hex(grey) }
        return require("catppuccin.special.bufferline").get_theme({ custom = { all = {
            indicator_selected = mark, tab_selected = mark, close_button_selected = quiet,
            buffer_visible = quiet, duplicate = quiet, duplicate_visible = quiet, tab = quiet,
            close_button = quiet, close_button_visible = quiet,
        } } })()
    end,
}
