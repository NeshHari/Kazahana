{-# OPTIONS_GHC -Wno-deprecations #-}

-- | Exclusive scratchpads: of these programs only one is in view at a time, because showing one
-- puts the others away. The config's own scratchpads (M-C-s) do that among themselves; this is a
-- second set with keys of its own.
--
-- xmonad-contrib calls this module deprecated in favour of NamedScratchpad. That one keeps a single
-- list for all of xmonad, which the config's own scratchpads already fill.
--
-- In xmonad.hs, with the other imports and in the list `parts`:
--
-- > import Drawer (drawerPart)
-- > drawerPart,
--
-- Keys: M-M1-i shows and hides the first, M-M1-S-i the second, M-M1-v puts away whichever is in view
module Drawer (drawerPart) where

import Custom.MyPart
import Custom.MyPrograms (inTerminal)
import XMonad
import XMonad.StackSet qualified as W
import XMonad.Util.ExclusiveScratchpads

-- | The name, the command, and how to know its window. className is the app id.
drawer :: ExclusiveScratchpads
drawer =
  mkXScratchpads
    [ ("log", inTerminal "drawer.log" "journalctl -f", className =? "drawer.log"),
      ("python", inTerminal "drawer.python" "python3", className =? "drawer.python")
    ]
    -- from the left, from the top, the width and the height, as parts of the screen
    (customFloating (W.RationalRect (1 / 5) (1 / 6) (3 / 5) (2 / 3)))

drawerPart :: Part
drawerPart =
  (part "drawer")
    { rules = xScratchpadsManageHook drawer,
      binds = [("M-M1-i", scratchpadAction drawer "log"), ("M-M1-S-i", scratchpadAction drawer "python"), ("M-M1-v", hideAll drawer)]
    }
