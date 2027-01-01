-- | Moving the focus between windows, and changing the main window.
module Custom.MyWindows
  ( focusSide,
    lastWindow,
    urgentWindow,
    comeTo,
    nextShown,
    shownBefore,
    toggleFloat,
    overOrUnder,
    promote,
    turnOthers,
    turnOthersBack,
    awayPart,
    mainPart,
    windowCalled,
    calledSo,
  )
where

import Control.Monad (void, when)
import Custom.MyPart
import Data.Char (isDigit)
import Data.List (find)
import Data.Map.Strict qualified as M
import Data.Monoid (All (..))
import Data.Set qualified as Set
import XMonad
import XMonad.Actions.GroupNavigation (Direction (History), nextMatch)
import XMonad.Actions.Minimize (maximizeWindow, minimizeWindow, withMinimized)
import XMonad.Actions.RotSlaves (rotSlavesDown, rotSlavesUp)
import XMonad.Actions.SwapPromote (masterHistoryHook, swapHybrid)
import XMonad.Hooks.UrgencyHook (readUrgents)
import XMonad.StackSet qualified as W
import XMonad.Util.ExtensibleState qualified as XS
import XMonad.Util.Minimize (Minimized (..))
import XMonad.Util.NamedScratchpad (scratchpadWorkspaceTag)
import XMonad.Util.Types (Direction2D (..))

-- | Focuses the nearest window on the left or right. WindowNavigation's Go looks
-- along a line from the middle, which can pass through the gap between two windows.
-- If only one window is visible, as in Tabs, this runs the other action instead.
focusSide :: Direction2D -> X () -> X ()
focusSide side other = withFocused $ \here -> do
  shown <- gets mapped
  wins <- gets (W.index . windowset)
  let seen = filter (`Set.member` shown) wins
      place w = withDisplay $ \d -> do
        a <- io (getWindowAttributes d w)
        let at f = fromIntegral (f a) :: Int
        pure (at wa_x, at wa_y, at wa_width, at wa_height)
  (x, y, w, h) <- place here
  others <- mapM (\o -> (,) o <$> place o) (filter (/= here) seen)
  let middle (a, b) = 2 * a + b
      found =
        [ ((abs (middle (x', w') - middle (x, w)), abs (middle (y', h') - middle (y, h)), y'), o)
          | (o, (x', y', w', h')) <- others,
            y' < y + h && y < y' + h',
            if side == L then middle (x', w') < middle (x, w) else middle (x', w') > middle (x, w)
        ]
  if length seen < 2 && length wins > 1
    then other
    else mapM_ (windows . W.focusWindow . snd) (if null found then Nothing else Just (minimum found))

-- | M-;: the window that had the focus before this one, on any workspace. Windows
-- that are put away and hidden scratchpads do not count.
lastWindow :: X ()
lastWindow = do
  away <- XS.gets minimizedStack
  nextMatch History $ do
    w <- ask
    place <- liftX (gets (W.findTag w . windowset))
    pure (w `notElem` away && maybe False (/= scratchpadWorkspaceTag) place)

-- | M-': the window that asked for attention last.
urgentWindow :: X ()
urgentWindow = readUrgents >>= mapM_ comeTo . take 1

-- | Focuses a window wherever it is, and brings it back if it is put away.
comeTo :: Window -> X ()
comeTo w = maximizeWindow w >> windows (W.focusWindow w)

-- | M-Tab and M-S-Tab: through all windows, with the tabs inside a tile, but without
-- those that are put away.
nextShown, shownBefore :: X ()
nextShown = past W.focusDown'
shownBefore = past W.focusUp'

past :: (W.Stack Window -> W.Stack Window) -> X ()
past step = withMinimized $ \away ->
  windows . W.modify' $ \st ->
    case filter ((`notElem` away) . W.focus) (take (length (W.integrate st)) (drop 1 (iterate step st))) of
      n : _ -> n
      [] -> st

-- | M-S-t: float the window in the middle of the screen, or put it back in the tiles.
toggleFloat :: Window -> X ()
toggleFloat w = windows $ \s ->
  if M.member w (W.floating s)
    then W.sink w s
    else W.float w (W.RationalRect (1 / 6) (1 / 6) (2 / 3) (2 / 3)) s

-- | M-S-;: from the tiles to the floating windows, and back.
overOrUnder :: X ()
overOrUnder = withMinimized $ \away -> windows $ \s -> case W.stack (W.workspace (W.current s)) of
  Nothing -> s
  Just st ->
    let floats = (`M.member` W.floating s)
        this = floats (W.focus st)
     in maybe s (`W.focusWindow` s) (find (\w -> floats w /= this && w `notElem` away) (W.down st ++ reverse (W.up st)))

-- | M-S-Return: makes the focused window the main one. If it is that already, the
-- place goes back to the window that had it before.
promote :: X ()
promote = void (swapHybrid True)

-- | M-S-. and M-S-,: every window but the main one moves on or back by one place.
-- The focus stays where it is.
turnOthers, turnOthersBack :: X ()
turnOthers = rotSlavesDown
turnOthersBack = rotSlavesUp

-- | Remembers which windows were main, for promote.
mainPart :: Part
mainPart = (part "main place") {changed = masterHistoryHook}

-- | Picking a window in the island also brings it back if it was put away: ewmh only
-- focuses it, and does nothing if it has the focus already. And when a window
-- closes, the focus can land on one that is put away, so move it to a visible one.
-- A program's own button for it does what M-- does.
awayPart :: Part
awayPart = (part "windows put away") {hears = [("_NET_ACTIVE_WINDOW", back)], happens = asked, changed = shown}
  where
    asked event = case event of
      -- a second time it would forget where the window floated
      WindowMinimizeRequested w -> All True <$ whenX (isClient w <&&> XS.gets (notElem w . minimizedStack)) (putAway w)
      _ -> pure (All True)
    -- Another window that is in use stays so.
    putAway w = do
      used <- gets (W.peek . windowset)
      minimizeWindow w
      whenJust used $ \u -> when (u /= w) $ windows (W.focusWindow u)
    back ws = case ws of
      w : _ -> XS.gets minimizedStack >>= mapM_ comeTo . filter (calledSo w)
      [] -> pure ()
    shown = withFocused $ \w -> withMinimized $ \away -> do
      here <- gets (W.index . windowset)
      when (w `elem` away && any (`notElem` away) here) nextShown

-- | The window with this number, which is how the island and scripts name one.
windowCalled :: String -> X (Maybe Window)
windowCalled n = gets (find (calledSo n) . W.allWindows . windowset)

calledSo :: String -> Window -> Bool
calledSo n = (== n) . filter isDigit . show
