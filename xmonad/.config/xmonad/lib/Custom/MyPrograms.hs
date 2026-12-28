-- | Go to a program's window, or start the program if it has none. From one of its
-- windows, go to the next, and from its only one back to the window before.
module Custom.MyPrograms (goGroup, goOrStart, goTo, programs, inTerminal) where

import Custom.MyChords
import Custom.MyIsland (orIsland)
import Custom.MyScratchpads (isPad, pad)
import Custom.MyTerminal (isTerminal)
import Custom.MyWindows (comeTo, lastWindow)
import Data.Char (toLower)
import Data.List (elemIndex)
import System.Directory (findExecutable)
import XMonad
import XMonad.Actions.WindowGo (ifWindows)
import XMonad.StackSet qualified as W
import XMonad.Util.Run (runProcessWithInput)

-- | Runs a program in its own terminal, with an app id to find the window by.
-- terminal.sh keeps it running when you move to another desktop.
inTerminal :: String -> String -> String
inTerminal called what = "exec ~/scripts/terminal.sh --gtk-single-instance=false --class=" ++ called ++ " -e " ++ what

-- | The key after M-C-g, the name for goTo, the description, and the action.
programs :: [(String, String, String, X ())]
programs =
  [ ("b", "browser", "Browser", browser),
    ("e", "editor", "Editor", editor),
    ("t", "terminal", "Terminal", goOrStart isTerminal "~/scripts/terminal.sh"),
    ("f", "files", "Files", orIsland "yazi" "files" (goOrStart (className =? "desk.folders") (inTerminal "desk.folders" "yazi")))
  ]

-- | The browser that opens links. Watari knows the app id of its windows.
browser :: X ()
browser = do
  called <- takeWhile (/= '\n') <$> runProcessWithInput "watari" ["browser", "name"] ""
  goOrStart (if null called then pure False else (== map toLower called) . map toLower <$> className) "watari browser"

-- | Neovim, or Utakata if that is not installed.
editor :: X ()
editor = io (findExecutable "nvim") >>= maybe (pad "utakata") (const (goOrStart (className =? "desk.editor") (inTerminal "desk.editor" "nvim")))

-- | M-C-g, then the letter of a program.
goGroup :: X ()
goGroup = chords "Go to, or start" Once [Chord key says go | (key, _, says, go) <- programs]

-- | The same by name, for scripts.
goTo :: String -> X ()
goTo called = sequence_ [go | (_, name, _, go) <- programs, name == called]

goOrStart :: Query Bool -> String -> X ()
goOrStart which start = ifWindows (which <&&> (not <$> isPad)) go (spawn start)
  where
    go ws = do
      here <- gets (W.peek . windowset)
      case (`elemIndex` ws) =<< here of
        Just _ | [_] <- ws -> lastWindow
        Just at -> comeTo (ws !! ((at + 1) `mod` length ws))
        Nothing -> mapM_ comeTo (take 1 ws)
