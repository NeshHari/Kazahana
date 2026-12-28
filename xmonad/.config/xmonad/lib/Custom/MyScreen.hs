-- | What happens when a screen comes or goes, and where the pointer goes when the
-- focus moves to another one.
module Custom.MyScreen (rescreenCfg, screensPart, placesPart, putBack, lastOn) where

import Control.DeepSeq (deepseq)
import Control.Monad (unless, when)
import Custom.MyBar (myBarCommand)
import Custom.MyPart
import Data.List (find, partition, sortOn)
import Data.Map.Strict qualified as M
import Data.Maybe (fromMaybe, isJust, isNothing)
import XMonad
import XMonad.Hooks.Rescreen
import XMonad.River (pointerPosition, windowRect)
import XMonad.StackSet qualified as W
import XMonad.Util.ExtensibleState qualified as XS

-- | kanshi arranges the screens (~/.config/kanshi/config), and a running island
-- follows by itself. This only starts the island if it is not running.
rescreenCfg :: RescreenConfig
rescreenCfg = def {afterRescreenHook = spawn myBarCommand}

newtype OnScreen = OnScreen (Maybe Int)

instance ExtensionClass OnScreen where
  initialValue = OnScreen Nothing

-- | When a key takes you to another screen, the pointer goes along, to the middle
-- of the focused window there. Within a screen it stays where it is.
screensPart :: Part
screensPart = (part "pointer") {changed = follow}
  where
    follow = do
      now <- gets (W.current . windowset)
      still <- gets (isNothing . dragging)
      OnScreen before <- XS.get
      let S here = W.screen now
          area = screenRect (W.screenDetail now)
      unless (before == Just here) $ do
        XS.put (OnScreen (Just here))
        at <- pointerPosition
        when (still && isJust before && maybe False (not . within area) at) $ do
          window <- maybe (pure Nothing) windowRect (W.focus <$> W.stack (W.workspace now))
          let Rectangle x y w h = fromMaybe area window
          warpPointer (x + fromIntegral (w `div` 2)) (y + fromIntegral (h `div` 2))
    within (Rectangle x y w h) (px, py) = px >= x && py >= y && px < x + fromIntegral w && py < y + fromIntegral h

-- | Where the screens are now, and which workspace was on which when there last were so many.
data ScreenPlaces = ScreenPlaces [Rectangle] (M.Map Int [(Rectangle, WorkspaceId)])

instance ExtensionClass ScreenPlaces where
  initialValue = ScreenPlaces [] M.empty

-- | Whenever the screens change xmonad itself puts the current workspace on the first
-- one. So a second screen that was pulled out and plugged in again, or only slept, came
-- back with the workspace of the first, and so did one that only got another scale.
-- Here so many screens get back what they last showed.
placesPart :: Part
placesPart = (part "workspaces on their screens") {changed = follow}
  where
    follow = do
      ws <- gets windowset
      ScreenPlaces before known <- XS.get
      let now = screenRect . W.screenDetail <$> sortOn W.screen (W.screens ws)
          to = if now == before then ws else maybe ws ((`putBack` ws) . lastOn now) (M.lookup (length now) known)
          mine = zip now (shown to)
      -- Only a change, and worked out at once: put off, each entry would keep the whole state it comes from.
      unless (now == before && M.lookup (length now) known == Just mine) $
        foldr (\(r, t) rest -> r `seq` t `deepseq` rest) () mine `seq` XS.put (ScreenPlaces now $! M.insert (length now) mine known)
      unless (shown to == shown ws) $ windows (const to)
    shown = map (W.tag . W.workspace) . sortOn W.screen . W.screens

-- | What these screens last showed. One that was switched off and on again is the last in the list
-- now, whichever it was before, so they are known by their places, and by their order only if one is
-- somewhere else.
lastOn :: Eq r => [r] -> [(r, i)] -> [i]
lastOn now were = fromMaybe (map snd were) (mapM (`lookup` were) now)

-- | Puts these workspaces on the screens, in their order. The current one stays current:
-- on its own screen if it is among them, else on the one where it is now. If there are
-- not as many as screens, or one is gone, nothing changes.
putBack :: (Ord s, Eq i) => [i] -> W.StackSet i l a s d -> W.StackSet i l a s d
putBack tags ws
  | length tags /= length screens || length found /= length tags = ws
  | otherwise = case partition ((== here) . W.tag . W.workspace) (zipWith (\s w -> s {W.workspace = w}) screens found) of
      ([c], others) -> ws {W.current = c, W.visible = others, W.hidden = filter ((`notElem` wanted) . W.tag) spaces}
      _ -> ws
  where
    here = W.currentTag ws
    screens = sortOn W.screen (W.screens ws)
    spaces = W.workspaces ws
    wanted
      | here `elem` tags = tags
      | otherwise = [if W.screen s == W.screen (W.current ws) then here else t | (s, t) <- zip screens tags]
    found = [w | t <- wanted, Just w <- [find ((== t) . W.tag) spaces]]
