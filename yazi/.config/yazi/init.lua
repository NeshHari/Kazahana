-- luacheck: globals Entity Status th ui ya

-- The size and the percentage stand on the terminal's own ground (`alt` in theme.toml). Yazi still draws their
-- rounded ends in the colour of that ground, and none given means the text's: two half discs, dark by day.
function Status:length()
	local h = self._current.hovered
	return ui.Line(" " .. ya.readable_size(h and h.cha.len or 0) .. " "):style(self:style().alt)
end
-- Its name in older versions.
Status.size = Status.length

function Status:percent()
	local at, of = self._current.cursor, #self._current.files
	local part = at > 0 and of > 0 and math.floor((at + 1) * 100 / of) or 0
	local said = part == 0 and "Top" or part == 100 and "Bot" or string.format("%2d%%", part)
	return ui.Line("  " .. said .. " "):style(self:style().alt)
end

-- An icon has the colour of its file's name. Yazi's own colours are fixed and from no theme of ours: in a dark
-- one some were black on black.
function Entity:icon()
	local icon = th.icon:match(self._file, { hovered = self._file.is_hovered })
	return icon and icon.text .. " " or ""
end

-- Only the selected row is a pill. The rows in the other two columns have no ground of their own, and yazi would
-- draw their round ends in the colour of the text: two loose half discs.
local ends = Entity.style_rev
function Entity:style_rev()
	return self._file.in_current and ends(self) or nil
end
