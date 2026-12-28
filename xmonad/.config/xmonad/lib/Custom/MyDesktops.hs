-- | Another desktop, live in a window over this one: niri or Hyprland with
-- everything on it still running. Watari asks for it; here it is a scratchpad
-- that covers the screen. While it has the focus it gets every key except
-- M-S-Escape, which hides it.
module Custom.MyDesktops
  ( desktopsPart,
    liveDesktops,
    isLive,
  )
where

import Control.Monad (unless, when)
import Custom.MyPart
import XMonad
import XMonad.Hooks.Modal
import XMonad.Prelude (isJust)
import XMonad.StackSet qualified as W
import XMonad.Util.NamedScratchpad

desktopsPart :: Part
desktopsPart = (part "live desktops") {hears = [("_WATARI_SHOW", mapM_ comes)], changed = keysFollow, modes = [liveMode]}
  where
    comes which = when (isJust (lookup which desktops)) $ namedScratchpadAction liveDesktops which

liveDesktops :: [NamedScratchpad]
liveDesktops = [NS which ("watari live " ++ which) (className =? app) (customFloating (W.RationalRect 0 0 1 1)) | (which, app) <- desktops]

-- | What Watari calls them, and the app id of their window.
desktops :: [(String, String)]
desktops = [("niri", "niri"), ("hyprland", "aquamarine")]

isLive :: Query Bool
isLive = (`elem` map snd desktops) <$> className

-- | Modal insists on a key that only ends the mode. It cannot be the one that
-- hides the desktop.
liveMode :: Mode
liveMode = modeWithExit "M-C-S-<Escape>" "live" (mkKeysEz [("M-S-<Escape>", putAway)])

-- | Hides the live desktop in use. It keeps running.
putAway :: X ()
putAway = withFocused $ \w -> do
  app <- runQuery className w
  case [which | (which, app') <- desktops, app' == app] of
    which : _ -> namedScratchpadAction liveDesktops which
    [] -> pure ()

-- | The mode is on while a live desktop has the focus.
keysFollow :: X ()
keysFollow = do
  live <- gets (W.peek . windowset) >>= maybe (pure False) (runQuery isLive)
  now <- (== Just "live") <$> logMode
  unless (live == now) $ if live then setMode "live" else when now exitMode
