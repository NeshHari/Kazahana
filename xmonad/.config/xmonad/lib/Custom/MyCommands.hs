-- | Commands by name, for scripts and for M-M1-x, and the menu for one window,
-- M-S-x. docs/COMMANDS.md lists the commands.
--
-- > xmonad --send XMONAD_COMMAND go-to-place mail
module Custom.MyCommands (Command (..), commands, commandMenu, windowMenu, commandsPart) where

import Control.Exception (IOException, try)
import Control.Monad (void)
import Custom.MyAsk
import Custom.MyEverywhere (everywhere, isEverywhere)
import Custom.MyIsland (announce)
import Custom.MyPart
import Custom.MyPlaces
import Custom.MyPrograms
import Custom.MyScratchpads
import Custom.MyWindows
import Custom.MyWorkspaces
import Data.List (find, intercalate)
import Data.Map.Strict qualified as M
import Text.Read (readMaybe)
import XMonad
import XMonad.Actions.Minimize (minimizeWindow)
import XMonad.StackSet qualified as W
import XMonad.Util.Types (Direction2D (..))

data Command = Command
  { called :: String,
    -- | Its arguments, for the list. Empty if it has none.
    takes :: String,
    does :: String,
    run :: [String] -> X ()
  }

commands :: [Command]
commands =
  [ plain "focus-next" "Focus the next window" nextShown,
    plain "focus-before" "Focus the previous window" shownBefore,
    plain "focus-last" "Focus the window you used last" lastWindow,
    plain "focus-urgent" "Focus the window that asks for attention" urgentWindow,
    Command "focus" "WINDOW" "Focus the window with that number" (\ws -> onWindow ws comeTo),
    plain "promote" "Make this the main window, or give the place back" promote,
    plain "turn" "Move every window but the main one on by one place" turnOthers,
    plain "float" "Float this window, or put it back in the tiles" (withFocused toggleFloat),
    Command "snap" "left | right | up | down" "Put this window on that half of the screen; with a second direction, on a quarter" (\ws -> sequence_ [snap way | [w] <- [ws], Just way <- [lookup w ways]]),
    plain "centre" "Move this window to the middle" centre,
    plain "everywhere" "Show this window on every workspace, or only here" (withFocused everywhere),
    plain "put-away" "Put this window away" (withFocused minimizeWindow),
    plain "close" "Close this window" kill,
    Command "go" (intercalate " | " [n | (_, n, _, _) <- programs]) "Go to that program, or start it" (mapM_ goTo . one),
    Command "pad" (intercalate " | " padNames) "Show or hide that scratchpad" (\ws -> if unwords ws `elem` padNames then pad (unwords ws) else pure ()),
    plain "pad-this" "Make this window a scratchpad, or a plain one again" (withFocused adopt),
    plain "pad-shown" "Show or hide the window you made a scratchpad" adopted,
    Command "go-to-place" "NAME" "Go to the workspace of that name, or make it" (goPlace . unwords),
    Command "take-to-place" "NAME" "Take this window to the workspace of that name, or make it" (takePlace . unwords),
    Command "workspace" "NUMBER" "Go to workspace 1 to 9" (numbered toWorkspace),
    Command "send-to-workspace" "NUMBER" "Send this window to workspace 1 to 9" (numbered takeTo),
    Command "swap-workspace" "NUMBER" "Swap places with that workspace" (numbered swapWith),
    plain "free-workspace" "Go to the next empty workspace" freeWorkspace,
    plain "next-layout" "Change to the next layout" (sendMessage NextLayout)
  ]
  where
    plain n what act = Command n "" what (const act)
    ways = [("left", L), ("right", R), ("up", U), ("down", D)]
    one ws = [w | [w] <- [ws]]
    numbered act ws = sequence_ [act n | [w] <- [ws], Just n <- [readMaybe w], n >= 1, n <= (9 :: Int)]
    onWindow ws act = mapM_ (\n -> windowCalled n >>= mapM_ act) (one ws)

-- | M-M1-x: choose a command that needs no arguments, or type one with them.
commandMenu :: X ()
commandMenu =
  question
    (choose "Run a command" "terminal" [Row (does c) (unwords [called c, takes c]) "" (const (run c [])) | c <- commands, null (takes c)])
      { hint = "What xmonad should do",
        fresh = "As written",
        written = Just (\_ text -> say (words text)),
        help = [("Enter", "Do it"), ("snap left", "or write one with its words")]
      }

say :: [String] -> X ()
say (name' : ws) = mapM_ (`run` ws) (find ((== name') . called) commands)
say [] = pure ()

-- | M-S-x, and M-C with the right mouse button: a menu for this window.
windowMenu :: X ()
windowMenu = withFocused $ \w -> do
  name' <- runQuery title w
  floats <- gets (M.member w . W.floating . windowset)
  stays <- isEverywhere w
  here <- gets (W.currentTag . windowset)
  places <- gets (filter (`notElem` [here, "NSP"]) . map W.tag . W.workspaces . windowset)
  let on act = const (windows (W.focusWindow w) >> act)
      line what more icon act = Row what more icon (on act)
  question
    (choose name' "select_window" $
        [ line (if floats then "Back into the tiles" else "Let it float") "Super+Shift+T" "picture_in_picture" (toggleFloat w),
          line (if stays then "Only on this workspace" else "On every workspace") "Super+Shift+V" "keep" (everywhere w),
          line "Left half" "Super+Ctrl+←" "splitscreen_left" (snap L),
          line "Right half" "Super+Ctrl+→" "splitscreen_right" (snap R),
          line "To the middle" "Super+Ctrl+Enter" "center_focus_strong" centre,
          line "To the main place" "Super+Shift+Enter" "star" promote,
          line "Make it a scratchpad" "Super+Ctrl+S, S" "layers" (adopt w),
          line "Put it away" "Super+-" "minimize" (minimizeWindow w),
          line "Close it" "Super+C" "close" (killWindow w)
        ]
          ++ [Row ("Send it to " ++ p) "With Shift you go along" "arrow_forward" (\along -> if along then windows (W.focusWindow w) >> takePlace p else windows (W.shiftWin p w)) | p <- places])
      { hint = "What to do with it" }

-- | The message has the same name as in XMonad.Hooks.ServerMode. The list goes
-- to _COMMANDS at the start, for scripts to read.
commandsPart :: Part
commandsPart =
  (part "commands")
    { hears = [("XMONAD_COMMAND", say)],
      starts = io (void (try (announce "_COMMANDS" (intercalate "\n" [called c ++ (if null (takes c) then "" else ' ' : takes c) ++ "\t" ++ does c | c <- commands])) :: IO (Either IOException ())))
    }
