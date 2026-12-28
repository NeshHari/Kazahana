-- The round ends are from lokesh-krishna's "bubbles", an example of lualine's (MIT).
local function wide() return vim.fn.winwidth(0) >= 60 end

require('lualine').setup {
    options = {
        component_separators = '|',
        section_separators = { left = '', right = '' },
    },
    sections = {
        lualine_a = {
            { 'mode', separator = { left = '' } },
        },
        lualine_b = { 'filename', { 'branch', cond = wide } },
        -- Only when the line ends are not the usual ones.
        lualine_c = { { 'fileformat', cond = function() return vim.bo.fileformat ~= 'unix' end } },
        lualine_x = {},
        lualine_y = { { 'filetype', cond = wide }, { 'progress', cond = wide } },
        lualine_z = {
            { 'location', separator = { right = '' } },
        },
    },
    inactive_sections = {
        lualine_a = { 'filename' },
        lualine_b = {},
        lualine_c = {},
        lualine_x = {},
        lualine_y = {},
        lualine_z = { 'location' },
    },
}
