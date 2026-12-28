-- luacheck: globals vim
local lazypath = vim.fn.stdpath('data') .. '/lazy/lazy.nvim'
if not vim.uv.fs_stat(lazypath) then
    local fetched = vim.fn.executable('git') == 1
    if fetched then
        -- The commit in lazy-lock.json, as for the other plugins. Cloned beside its place and then renamed: after a
        -- lost connection, half a clone would break every later start.
        local lock = vim.fn.readblob(vim.fn.stdpath('config') .. '/lazy-lock.json')
        local commit = vim.json.decode(lock)['lazy.nvim'].commit
        local new = lazypath .. '.new'
        vim.fn.delete(new, 'rf')
        for _, words in ipairs({
            { 'clone', '--filter=blob:none', '--no-checkout', 'https://github.com/folke/lazy.nvim.git', new },
            { '-C', new, 'checkout', '--quiet', commit },
        }) do
            -- Gives up on a server that sends less than 1 KB/s for a minute.
            vim.fn.system(vim.list_extend({ 'git', '-c', 'http.lowSpeedLimit=1000', '-c', 'http.lowSpeedTime=60' }, words))
            fetched = fetched and vim.v.shell_error == 0
        end
        fetched = fetched and vim.uv.fs_rename(new, lazypath) == true
        vim.fn.delete(new, 'rf')
    end
    -- Without the plugins, every file in after/plugin would stop with an error.
    if not fetched then
        vim.go.loadplugins = false
        vim.notify('No plugins yet: they are downloaded at the first start with git and a network.', vim.log.levels.WARN)
        return
    end
end
vim.opt.rtp:prepend(lazypath)

-- The lock file is in the state folder, because lazy rewrites it at every update, and in
-- the config folder that would stop the next watari update. It starts as a copy of the one
-- beside init.lua, and later takes over only plugins that are new there.
local lockfile = vim.fn.stdpath('state') .. '/lazy-lock.json'
do
    local function read(path)
        local f = io.open(path)
        if not f then return {} end
        local ok, all = pcall(vim.json.decode, f:read('*a'))
        f:close()
        return ok and type(all) == 'table' and all or nil
    end
    local ours = read(vim.fn.stdpath('config') .. '/lazy-lock.json')
    local theirs = read(lockfile)
    -- Leave a broken one alone.
    if ours and theirs then
        local all = vim.tbl_extend('force', ours, theirs)
        if vim.tbl_count(all) > vim.tbl_count(theirs) then
            vim.fn.mkdir(vim.fn.stdpath('state'), 'p')
            vim.fn.writefile({ vim.json.encode(all) }, lockfile)
        end
    end
end
require('lazy').setup('plugins', { lockfile = lockfile })

-- On the first start lazy shows its window while it installs. Close it when that is
-- done, unless something failed.
local view = require("lazy.view")
if view.visible() then
    local failed = false
    for _, plugin in pairs(require("lazy.core.config").plugins) do
        failed = failed or require("lazy.core.plugin").has_errors(plugin)
    end
    if not failed then view.view:close() end
end
