-- | A magnifying glass: Tall, but the window in use is larger than its tile and lies over its
-- neighbours. The main window keeps its size.
--
-- In lib/Custom/MyLayouts.hs, with the other imports and in place of the line that begins the same:
--
-- > import Lens (lens)
-- > choice = tiles Tall ||| lens ||| tiles BSP ||| renamed [Replace "Tabs"] Simplest ||| tiles Middle ||| tiles Grid ||| tiles Pair ||| tiles Strip
--
-- Keys: M-Space reaches it, as the second layout
module Lens (lens) where

import Custom.MyTiles
import XMonad.Layout.LayoutModifier (ModifiedLayout)
import XMonad.Layout.Magnifier (Magnifier, magnifiercz')
import XMonad.Layout.Renamed

-- | How much larger: 1.4 is 40 percent.
lens :: ModifiedLayout Rename (ModifiedLayout Magnifier Tiles) a
lens = renamed [Replace "Lens"] (magnifiercz' 1.4 (tiles Tall))
