-- | Types a text for you: an address, a greeting, the date. The keys go to the window in use as if
-- you had pressed them, so it works in every program.
--
-- In xmonad.hs, with the other imports and in the list `parts`:
--
-- > import Snippets (snippetsPart)
-- > snippetsPart,
--
-- Keys: M-M1-e, then the letter of the text
module Snippets (snippetsPart) where

import Custom.MyChords (After (..), Chord (..), chords)
import Custom.MyPart
import Data.Time (defaultTimeLocale, formatTime, getZonedTime)
import XMonad
import XMonad.Util.Paste (pasteString)

-- | Only what a US keyboard has: letters, digits and signs.
snippets :: [Chord]
snippets =
  [ Chord "m" "Address" (pasteString "me@example.org"),
    Chord "g" "Greeting" (pasteString "Kind regards, "),
    Chord "d" "Date" (io (formatTime defaultTimeLocale "%Y-%m-%d" <$> getZonedTime) >>= pasteString)
  ]

snippetsPart :: Part
snippetsPart = (part "snippets") {binds = [("M-M1-e", chords "Write" Once snippets)]}
