-- | A spiral: every window takes the same share of what the one before it has left.
--
-- In lib/Custom/MyLayouts.hs, with the other imports and in place of the line that begins the same:
--
-- > import Spiral (spiral')
-- > choice = tiles Tall ||| spiral' ||| tiles BSP ||| renamed [Replace "Tabs"] Simplest ||| tiles Middle ||| tiles Grid ||| tiles Pair ||| tiles Strip
--
-- Keys: M-Space reaches it, as the second layout
module Spiral (spiral') where

import XMonad.Layout.LayoutModifier (ModifiedLayout)
import XMonad.Layout.Renamed
import XMonad.Layout.Spiral (SpiralWithDir, spiral)

-- | The ratio of one window to the next: 1 would make them equal.
spiral' :: ModifiedLayout Rename SpiralWithDir a
spiral' = renamed [Replace "Spiral"] (spiral (6 / 7))
