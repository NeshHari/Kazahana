require('gitsigns').setup({
    signs = {
        add = { text = '│' },
        change = { text = '│' },
    },
    attach_to_untracked = true,
    current_line_blame_formatter = '<author>, <author_time:%Y-%m-%d> - <summary>',
    preview_config = { border = 'single' },
})
