-- | The next window you open floats, or every new one until you say otherwise. For a program you
-- want over the others once, without a rule for it.
--
-- In xmonad.hs, with the other imports and in the list `parts`:
--
-- > import FloatNext (floatNextPart)
-- > floatNextPart,
--
-- Keys: M-M1-z the next one, M-M1-S-z all new ones, on and off
module FloatNext (floatNextPart) where

import Custom.MyPart
import Look (words')
import XMonad
import XMonad.Actions.ShowText (flashText, handleTimerEvent)
import XMonad.Hooks.FloatNext

floatNextPart :: Part
floatNextPart =
  (part "float next")
    { rules = floatNextHook,
      happens = handleTimerEvent,
      binds =
        [ ("M-M1-z", toggleFloatNext >> willFloatNext >>= say "The next window floats" "The next window is a tile"),
          ("M-M1-S-z", toggleFloatAllNew >> willFloatAllNew >>= say "New windows float" "New windows are tiles")
        ]
    }
  where
    say :: String -> String -> Bool -> X ()
    say yes no is = flashText words' 1 (if is then yes else no)
