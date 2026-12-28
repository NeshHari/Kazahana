-- | GridSelect: all windows of all workspaces as a grid. A few letters leave those that match,
-- the arrows move, Return takes one, Escape leaves.
--
-- In xmonad.hs, with the other imports and in the list `parts`:
--
-- > import Grid (gridPart)
-- > gridPart,
--
-- Keys: M-M1-g goes to a window, M-M1-S-g brings one here
module Grid (gridPart) where

import Custom.MyPart
import Look (grid)
import XMonad.Actions.GridSelect

gridPart :: Part
gridPart = (part "grid") {binds = [("M-M1-g", goToSelected grid), ("M-M1-S-g", bringSelected grid)]}
