-- | Which windows are terminals, and the name of a window's program.
--
-- A desktop that is live inside another runs its own Ghostty, with the name of the
-- desktop appended to the app id (scripts/terminal.sh). It counts as the same program.
module Custom.MyTerminal (isTerminal, programName) where

import Data.List (isPrefixOf)
import XMonad

programName :: Query String
programName = (\name -> if (ghostty ++ ".") `isPrefixOf` name then ghostty else name) <$> className

isTerminal :: Query Bool
isTerminal = programName =? ghostty

ghostty :: String
ghostty = "com.mitchellh.ghostty"
