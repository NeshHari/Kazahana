-- | One program keeps a column at the left edge, whatever else opens: a chat, notes, a player. The
-- other windows share the rest as in Tall.
--
-- In lib/Custom/MyLayouts.hs, with the other imports and in place of the line that begins the same:
--
-- > import Beside (beside)
-- > choice = tiles Tall ||| beside ||| tiles BSP ||| renamed [Replace "Tabs"] Simplest ||| tiles Middle ||| tiles Grid ||| tiles Pair ||| tiles Strip
--
-- Keys: M-Space reaches it, as the second layout
module Beside (beside) where

import Custom.MyTiles
import XMonad hiding (Tall)
import XMonad.Layout.IM (AddRoster, Property (..), withIM)
import XMonad.Layout.LayoutModifier (ModifiedLayout)
import XMonad.Layout.Renamed

-- | Its share of the width, and the program by its app id. "wlrctl toplevel list" shows that.
beside :: ModifiedLayout Rename (ModifiedLayout AddRoster Tiles) Window
beside = renamed [Replace "Beside"] (withIM (1 / 4) (ClassName "utakata") (tiles Tall))
