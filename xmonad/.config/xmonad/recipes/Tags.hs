-- | Window tags: mark windows that belong together, wherever they are, then go from one to the
-- next or fetch them all.
--
-- In xmonad.hs, with the other imports and in the list `parts`:
--
-- > import Tags (tagsPart)
-- > tagsPart,
--
-- Keys: M-M1-y marks a window or clears it, M-M1-u goes to the next marked one, M-M1-S-u brings all of them here
module Tags (tagsPart) where

import Custom.MyPart
import XMonad
import XMonad.Actions.TagWindows

-- | One mark is enough for one key. For several, give each its own name and keys, or ask for
-- the name with 'tagPrompt'.
mark :: String
mark = "marked"

tagsPart :: Part
tagsPart =
  (part "tags")
    { binds =
        [ ("M-M1-y", withFocused $ \w -> hasTag mark w >>= \is -> if is then delTag mark w else addTag mark w),
          ("M-M1-u", focusDownTaggedGlobal mark),
          ("M-M1-S-u", withTaggedGlobalP mark shiftHere)
        ]
    }
