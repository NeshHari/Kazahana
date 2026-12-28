-- | Writes a line into an org file without leaving the window. "Call the bank +s fri 14:00" is a task
-- for Friday at two, "+s today" one for today, and "+d 2 jan" is due on the second of January.
--
-- In xmonad.hs, with the other imports and in the list `parts`:
--
-- > import Jot (jotPart)
-- > jotPart,
--
-- Keys: M-M1-o
module Jot (jotPart) where

import Custom.MyPart
import Look (prompt)
import XMonad.Prompt.OrgMode (orgPrompt)

-- | The file is in your home, unless it begins with "/".
jotPart :: Part
jotPart = (part "jot") {binds = [("M-M1-o", orgPrompt prompt "TODO" "notes.org")]}
