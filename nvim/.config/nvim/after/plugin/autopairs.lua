local npairs = require("nvim-autopairs")

npairs.setup({
    check_ts = true,
    -- No pairs inside these syntax nodes. false: no such check for the language.
    ts_config = {
        lua = { 'string' },
        javascript = { 'template_string' },
        java = false,
    },
    enable_check_bracket_line = true
})

-- Add brackets after a completed function.
local cmp_autopairs = require('nvim-autopairs.completion.cmp')
local cmp = require('cmp')
cmp.event:on(
    'confirm_done',
    cmp_autopairs.on_confirm_done()
)
