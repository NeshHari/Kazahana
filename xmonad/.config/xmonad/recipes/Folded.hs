-- | The main window, and beside it the others folded like an accordion: the one in use is open, of
-- the rest you see a strip. M-h and M-l move the edge between the two.
--
-- In lib/Custom/MyLayouts.hs, with the other imports and in place of the line that begins the same:
--
-- > import Folded (folded)
-- > choice = tiles Tall ||| folded ||| tiles BSP ||| renamed [Replace "Tabs"] Simplest ||| tiles Middle ||| tiles Grid ||| tiles Pair ||| tiles Strip
--
-- Keys: M-Space reaches it, as the second layout
module Folded (folded) where

import XMonad
import XMonad.Layout.Accordion (Accordion (..))
import XMonad.Layout.LayoutModifier (ModifiedLayout)
import XMonad.Layout.Master (AddMaster, mastered)
import XMonad.Layout.Renamed

folded :: ModifiedLayout Rename (ModifiedLayout AddMaster Accordion) Window
folded = renamed [Replace "Folded"] (mastered (3 / 100) (3 / 5) Accordion)
