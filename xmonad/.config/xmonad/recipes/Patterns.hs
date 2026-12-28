-- | Rules with regular expressions: one line for a whole family of windows, from xmonad-extras. The
-- config's own rules (lib/Custom/MyManagement.hs) compare whole names.
--
-- In xmonad.hs, with the other imports and in the list `parts`:
--
-- > import Patterns (patternsPart)
-- > patternsPart,
--
-- Keys: none
module Patterns (patternsPart) where

import Custom.MyPart
import XMonad
import XMonad.Hooks.ManageHelpers (doCenterFloat)
import XMonad.Util.WindowPropertiesRE ((~?))

-- | className is the app id; "wlrctl toplevel list" shows them. Of a title only the one counts that
-- the window has when it opens.
patternsPart :: Part
patternsPart =
  (part "patterns")
    { rules =
        composeAll
          [ className ~? "^(steam_app_|gamescope|lutris)" --> doShift "four",
            title ~? "(Settings|Preferences|Properties)$" --> doCenterFloat
          ]
    }
