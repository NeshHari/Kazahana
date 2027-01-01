-- | Puts the desktop together. Each module in lib/Custom does one thing and
-- exports it as a Part (lib/Custom/MyPart.hs). To add something, write a module
-- or take one from recipes, and put its part into `parts`. docs/XMONAD.md shows how,
-- and has a table of what to change where.
module Main (main) where

import Custom.MyAsk (askPart)
import Custom.MyBar (barPart)
import Custom.MyCheck (checkConfig)
import Custom.MyCommands (commandsPart)
import Custom.MyCrossing (crossingPart)
import Custom.MyDecorations (myBorderWidth, myFocusedBorderColor, myNormalBorderColor, myTabRadius)
import Custom.MyDesktops (desktopsPart)
import Custom.MyEffects (calmPart, withEffects)
import Custom.MyEverywhere (everywherePart)
import Custom.MyFocus (focusPart)
import Custom.MyFullscreen (fullscreenPart)
import Custom.MyHyper (hyperPart)
import Custom.MyIsland (islandPart)
import Custom.MyKeyList (myKeys)
import Custom.MyLayouts (layoutsPart, myLayoutHook)
import Custom.MyManagement (calmActivation, rulesPart)
import Custom.MyMouse (dragPart, myMouseBindings)
import Custom.MyOwnKeys (ownKeys)
import Custom.MyPart
import Custom.MyScratchpads (padsPart)
import Custom.MyScreen (placesPart, rescreenCfg, screensPart)
import Custom.MyStartupApps (startPart)
import Custom.MyTerminal (isTerminal)
import Custom.MyWindows (awayPart, mainPart)
import Custom.MyWorkspaces (myWorkspaces, workspacesPart)
import Control.Exception (IOException, try)
import Control.Monad (void)
import Data.Maybe (isJust)
import System.Environment (getArgs, getEnv, lookupEnv, setEnv)
import System.Exit (exitFailure)
import System.IO (hPutStrLn, stderr)
import System.Posix.IO (FdOption (CloseOnExec), setFdOption)
import XMonad
import XMonad.Actions.GroupNavigation (historyHook)
import XMonad.Hooks.EwmhDesktops
import XMonad.Hooks.Rescreen (rescreenHook)
import XMonad.Hooks.UrgencyHook (NoUrgencyHook (..), withUrgencyHook)
import XMonad.Hooks.WindowSwallowing (swallowEventHook)
import XMonad.Layout.Decoration (roundedDecorations)
import XMonad.Util.EZConfig (additionalKeysP)
import XMonad.Util.Hacks (javaHack)
import XMonad.Util.NamedScratchpad (scratchpadWorkspaceTag)
import XMonad.Util.WorkspaceCompare (filterOutWs)

-- | They run in this order, and if two have a rule for the same window, the
-- first one wins. The bar comes last: it tells the island the state that all
-- the others have left.
parts :: [Part]
parts =
  [ startPart,
    layoutsPart,
    placesPart,
    (part "swallow") {happens = swallowEventHook isTerminal (not <$> isTerminal)},
    padsPart,
    askPart,
    commandsPart,
    workspacesPart,
    everywherePart,
    awayPart,
    mainPart,
    screensPart,
    dragPart,
    rulesPart,
    fullscreenPart,
    focusPart,
    calmPart,
    (part "the window before") {changed = historyHook},
    desktopsPart,
    crossingPart,
    hyperPart,
    islandPart,
    barPart
  ]

main :: IO ()
main = do
  args <- getArgs
  run <- lookupEnv "XDG_RUNTIME_DIR"
  case args of
    ["--check"] -> check
    -- What the island reads would go to /tmp then, where every user can write.
    [] | maybe True null run -> hPutStrLn stderr "xmonad: XDG_RUNTIME_DIR is not set" >> exitFailure
    _ -> start

-- | `build` runs a new binary with --check before it replaces the old one.
check :: IO ()
check = case checkConfig mod4Mask myKeys parts of
  [] -> pure ()
  wrong -> mapM_ (hPutStrLn stderr . ("wrong: " ++)) wrong >> exitFailure

start :: IO ()
start = do
  -- GHC's runtime begins with a pipe that it lets every program inherit, the next xmonad as well: each restart, so
  -- each new theme, would leave one more open for as long as the session lasts, until no more files can be opened.
  mapM_ (\fd -> void (try (setFdOption fd CloseOnExec True) :: IO (Either IOException ()))) [3 .. 255]
  -- shows the error when a new config does not compile
  home <- getEnv "HOME"
  setEnv "XMONAD_XMESSAGE" (home ++ "/.config/xmonad/say-wrong")
  -- Watari sets this after the compositor has crashed twice: no effects
  plain <- isJust <$> lookupEnv "XMONAD_PLAIN"
  own <- ownKeys
  xmonad
    . (if plain then id else withEffects)
    . roundedDecorations myTabRadius
    . javaHack
    . rescreenHook rescreenCfg
    . withUrgencyHook NoUrgencyHook
    . addEwmhWorkspaceSort (pure (filterOutWs [scratchpadWorkspaceTag]))
    -- a window on another workspace cannot take the focus, only ask for it
    . setEwmhActivateHook calmActivation
    . ewmh
    . withParts parts
    $ def
      { terminal = "ghostty",
        focusFollowsMouse = False,
        borderWidth = myBorderWidth,
        modMask = mod4Mask,
        workspaces = myWorkspaces,
        normalBorderColor = myNormalBorderColor,
        focusedBorderColor = myFocusedBorderColor,
        keys = const mempty,
        mouseBindings = myMouseBindings,
        layoutHook = myLayoutHook
      }
      `additionalKeysP` myKeys
      -- last, so that your own key replaces ours
      `additionalKeysP` own
