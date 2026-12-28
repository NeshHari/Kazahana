-- | Three pockets for windows: put any window into one, and the same key shows and hides it from
-- then on, on whichever workspace you are. The config itself has one such place (M-C-s s).
-- Super+Q forgets which window is in which pocket: show them first, or fetch one with the recipe Grid.
--
-- In xmonad.hs, with the other imports and in the list `parts`:
--
-- > import Pockets (pocketsPart)
-- > pocketsPart,
--
-- Keys: M-M1-S-6, 7 and 8 put this window in or take it out, M-M1-6, 7 and 8 show and hide
module Pockets (pocketsPart) where

import Custom.MyPart
import XMonad
import XMonad.Util.NamedScratchpad (dynamicNSPAction, toggleDynamicNSP)

pocketsPart :: Part
pocketsPart =
  (part "pockets")
    { binds =
        concat
          [ [("M-M1-S-" ++ n, withFocused (toggleDynamicNSP ("pocket" ++ n))), ("M-M1-" ++ n, dynamicNSPAction ("pocket" ++ n))]
          | n <- ["6", "7", "8"]
          ]
    }
