-- | Where a new window goes. Only the first rule that fits applies: a dialog in the
-- middle of its parent, a small tool or a window of fixed size in the middle of
-- the screen, a game over everything, picture in picture in the corner, and all
-- others in the tiles, after the focused window. Your own rules go into `yours`.
module Custom.MyManagement (rulesPart, calmActivation) where

import Custom.MyCrossing (quiet)
import Custom.MyDesktops (isLive)
import Custom.MyEverywhere (isEverywhere, stick)
import Custom.MyPart
import Custom.MyPlaces (fraction, roomHere)
import Custom.MyScratchpads
import Data.List (find, isPrefixOf, isSuffixOf)
import Data.Map.Strict qualified as M
import XMonad
import XMonad.Actions.Minimize (maximizeWindow)
import XMonad.Hooks.InsertPosition
import XMonad.Hooks.ManageHelpers
import XMonad.Hooks.OnPropertyChange (onXPropertyChange)
import XMonad.Hooks.UrgencyHook (doAskUrgent)
import XMonad.River (windowRect)
import XMonad.StackSet qualified as W

-- | Your own rules, which come before the ones below. The first that fits is the only
-- one. A window's className is its app id; "wlrctl toplevel list" shows them.
--
-- > className =? "org.mozilla.Thunderbird" -?> doShift "three"
-- > className =? "mpv" -?> doCenterFloat
yours :: [MaybeManageHook]
yours = []

rulesPart :: Part
rulesPart = (part "rules") {rules = placing, happens = onXPropertyChange "WM_NAME" placing}

placing :: ManageHook
placing =
  composeOne $
    [ -- The title can arrive after the window, so this rule also runs on a change of title.
      isPicture <&&> (not <$> stuck) -?> inCorner,
      not <$> isNew -?> idHook
    ]
    ++ yours
    ++ [
      isPad <||> isLive -?> calm idHook,
      isDialog -?> calm overParent,
      isTool -?> calm doCenterFloat,
      isGame <||> isFullscreen -?> calm doFullFloat,
      isFixed -?> calm doCenterFloat,
      -- It comes back from another desktop, where you are typing already.
      quiet -?> insertPosition Below Older,
      -- Something covers the whole screen, so the new window opens behind it.
      isCovered -?> insertPosition Below Older,
      pure True -?> insertPosition Below Newer
    ]
  where
    stuck = ask >>= liftX . isEverywhere
    calm hook = hook <> (quiet --> insertPosition Below Older)

-- | The rules run again when a title changes (see rulesPart), but a window that
-- already has its place keeps it.
isNew :: Query Bool
isNew = ask >>= \w -> liftX (gets (not . W.member w . windowset))

-- | Picture in picture, by the titles browsers give it.
isPicture :: Query Bool
isPicture = (`elem` ["Picture-in-Picture", "Picture in picture", "Picture in Picture"]) <$> title

-- | In the lower right corner, on every workspace, without taking the focus.
inCorner :: ManageHook
inCorner = do
  w <- ask
  place <- liftX $ do
    stick w
    Rectangle x y rw rh <- roomHere
    screen <- gets (screenRect . W.screenDetail . W.current . windowset)
    let ww = max 320 (rw `div` 4); wh = ww * 9 `div` 16
    pure (fraction screen (Rectangle (x + fromIntegral (rw - ww)) (y + fromIntegral (rh - wh)) ww wh))
  new <- isNew
  (if new then insertPosition Below Older else idHook) <> doF (W.float w place)

-- | Tools that are small by nature.
isTool :: Query Bool
isTool = any' <$> className
  where
    any' app = app `elem` ["com.gabm.satty", "org.pulseaudio.pavucontrol", "pavucontrol", "nm-connection-editor", "org.gnome.Calculator", "org.gnome.FileRoller"] || any (`isPrefixOf` app) ["xdg-desktop-portal", "blueman-", ".blueman-"]

isGame :: Query Bool
isGame = game <$> className
  where game app = app == "gamescope" || "steam_app_" `isPrefixOf` app || ".exe" `isSuffixOf` app

-- | It cannot be resized, so it would not fit a tile.
isFixed :: Query Bool
isFixed = ask >>= \w -> liftX (withDisplay (`isFixedSizeOrTransient` w))

-- | In the middle of its parent, on the parent's workspace, which may be on another screen.
overParent :: ManageHook
overParent = do
  w <- ask
  parent <- transientTo
  at <- maybe (pure Nothing) (liftX . windowRect) parent
  ws <- liftX (gets windowset)
  (_, W.RationalRect _ _ w' h') <- liftX (floatLocation w)
  let size = screenRect . W.screenDetail
      here = size (W.current ws)
      shows s = Just (W.tag (W.workspace s)) == (parent >>= (`W.findTag` ws))
      screen = maybe here size (find shows (W.screens ws))
      -- Its size comes in parts of the screen in use, which may be the larger one.
      dw = min 0.98 (w' * fromIntegral (rect_width here) / fromIntegral (rect_width screen))
      dh = min 0.98 (h' * fromIntegral (rect_height here) / fromIntegral (rect_height screen))
      W.RationalRect px py pw ph = maybe (W.RationalRect 0 0 1 1) (fraction screen) at
      inside len from = max 0.01 (min (0.99 - len) from)
  maybe idHook (\p -> doF (\s -> maybe s (\t -> W.shiftWin t w s) (W.findTag p s))) parent <> doF (W.float w (W.RationalRect (inside dw (px + (pw - dw) / 2)) (inside dh (py + (ph - dh) / 2)) dw dh))

-- | The focused window covers the whole screen: a game, a film.
isCovered :: Query Bool
isCovered = liftX $ gets $ \st ->
  let s = windowset st in maybe False (\w -> M.lookup w (W.floating s) == Just (W.RationalRect 0 0 1 1)) (W.peek s)

-- | A window asks to be activated. On a visible workspace it gets the focus, and
-- comes back if it was put away. On any other it is only marked urgent: the
-- island shows that, and M-' goes there. Nothing pulls you away while you type.
calmActivation :: ManageHook
calmActivation = do
  w <- ask
  here <- liftX $ gets (elem w . concatMap (W.integrate' . W.stack . W.workspace) . W.screens . windowset)
  covered <- isCovered
  comes <- quiet
  if comes then idHook else if here && not covered then liftX (maximizeWindow w) >> doFocus else doAskUrgent
