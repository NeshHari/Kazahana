-- | The mouse: M and a button on a window, and dragging a tile onto another.
module Custom.MyMouse (myMouseBindings, dragPart) where

import Control.Concurrent (forkIO, threadDelay)
import Control.Monad (void, when)
import Custom.MyDesktops (isLive)
import Custom.MyCommands (windowMenu)
import Custom.MyEffects (atOnce)
import Custom.MyFocus (DeepFocus (..))
import Custom.MyIsland (island, carry)
import Custom.MyPart
import Custom.MyPlaces (dropAt, previewSpot, previewStarts, spotAt, tileOn)
import Data.IORef
import Data.List (minimumBy)
import Data.Map qualified as M
import Data.Maybe (catMaybes, isJust, isNothing, listToMaybe)
import Data.Ord (comparing)
import Data.Time.Clock.POSIX (getPOSIXTime)
import XMonad
import XMonad.Actions.FlexibleResize qualified as Flex
import XMonad.Hooks.Modal (Mode, modeWithExit, mkKeysEz, logMode, setMode, exitMode)
import XMonad.River (pointerPosition, postAction, windowRect)
import XMonad.StackSet qualified as W
import XMonad.Util.ExtensibleState qualified as XS

myMouseBindings :: XConfig l -> M.Map (KeyMask, Button) (Window -> X ())
myMouseBindings XConfig {XMonad.modMask = modm} =
  M.fromList
    [ ( (modm, button1),
        \w -> movable w $ grab w
      ),
      ((modm, button2), \w -> focus w >> windows W.shiftMaster),
      ( (modm .|. shiftMask, button3),
        \w -> movable w $ focus w >> Flex.mouseResizeWindow w >> windows W.shiftMaster
      ),
      ((modm, button3), const (island "menu")),
      -- Deep focus on the window clicked. The wheel (buttons 4 and 5) sets its size.
      ((modm .|. controlMask, button1), \w -> focus w >> sendMessage DeepToggle),
      -- The menu for the window clicked, as with M-S-x.
      ((modm .|. controlMask, button3), \w -> focus w >> windowMenu),
      ((modm .|. controlMask, button4), const (spawn "watari focus size +5")),
      ((modm .|. controlMask, button5), const (spawn "watari focus size -5"))
    ]
  where
    -- A live desktop covers the screen and stays there.
    movable w act = runQuery isLive w >>= \live -> if live then pure () else act

dragPart :: Part
dragPart = (part "drag") {modes = [dragMode], hears = [("_CARRY_COVERED", mapM_ settle . take 1)]}

-- | The window stack does not change during the grab, only on release.
dragMode :: Mode
dragMode = modeWithExit "M-C-S-<Escape>" "carry" (mkKeysEz [("<Escape>", cancel), ("M-<Escape>", cancel)])
  where cancel = exitMode >> carry "return-tile"

-- | A tile dropped on another: the token of the grab, and the swap. The swap waits
-- until the island covers the place; without that the window would already be
-- there while its drop still comes down.
newtype Landing = Landing (Maybe (String, X ()))

instance ExtensionClass Landing where
  initialValue = Landing Nothing

-- | Runs the swap: when the island says that its cover is on the screen, or when it
-- has not said so in time.
settle :: String -> X ()
settle token = do
  Landing landing <- XS.get
  case landing of
    Just (which, act) | which == token -> XS.put (Landing Nothing) >> act
    _ -> pure ()

-- | Runs a swap that still waits for its cover.
settleNow :: X ()
settleNow = XS.get >>= \(Landing landing) -> mapM_ (settle . fst) landing

-- | Where a tile can be dropped: on another tile, or on a workspace without tiles.
data Place = Tile Window | Bare WorkspaceId deriving (Eq)

type Slot = (Place, Rectangle)

-- | The visible tiles, and for a screen without tiles its whole room. Coordinates
-- are global across the outputs.
slots :: X [Slot]
slots = do
  s <- gets windowset
  let tiles sc = filter (`M.notMember` W.floating s) (W.integrate' (W.stack (W.workspace sc)))
      on sc = case tiles sc of
        [] -> (\room -> [(Bare (W.tag (W.workspace sc)), room)]) <$> tileOn sc
        ws -> catMaybes <$> mapM (\w -> fmap ((,) (Tile w)) <$> windowRect w) ws
  concat <$> mapM on (W.screens s)

-- | The slot under the pointer, or in a gap the closest one. On an exact tie the
-- first in the list wins, which is the source.
nearest :: Position -> Position -> [Slot] -> Slot
nearest x y = minimumBy (comparing distance)
  where
    axis p a size = max 0 (max (fromIntegral a - fromIntegral p) (fromIntegral p - fromIntegral a - fromIntegral size)) :: Int
    distance (_, Rectangle a b width height) =
      let dx = axis x a width; dy = axis y b height in dx * dx + dy * dy

bring :: Window -> Place -> WindowSet -> WindowSet
bring w (Tile other) = exchange w other
bring w (Bare tag) = W.focusWindow w . W.shiftWin tag w

exchange :: Window -> Window -> WindowSet -> WindowSet
exchange a b = W.focusWindow a . W.mapWorkspace replace
  where
    replace ws = ws { W.stack = fmap (fmap swap) (W.stack ws) }
    swap w | w == a = b
           | w == b = a
           | otherwise = w

-- | A floating window follows the pointer. Dropped at an edge of the screen it takes
-- that half, in a corner the quarter, at the top the whole screen. The island shows
-- the place before you let go.
moveAndSnap :: Window -> X ()
moveAndSnap w = do
  over <- io (newIORef Nothing)
  previewStarts
  mouseMoveWindow w
  modify $ \st -> st { dragging = around over <$> dragging st }
  where
    around over (motion, done) =
      ( \x y -> do
          void (motion x y)
          under <- gets (filter (inside x y . screenRect . W.screenDetail) . W.screens . windowset)
          let spot = listToMaybe [(W.screen s, at) | s <- under, Just at <- [spotAt (screenRect (W.screenDetail s)) (x, y)]]
          before <- io (readIORef over)
          when (spot /= before) $ io (writeIORef over spot) >> maybe previewStarts (previewSpot . Just) spot,
        do
          void done
          spot <- io (readIORef over)
          previewSpot Nothing
          -- It may be on another screen now, which then becomes the one in use.
          maybe (focus w) (`dropAt` w) spot
      )
    inside x y (Rectangle a b width height) = x >= a && y >= b && x < a + fromIntegral width && y < b + fromIntegral height

-- | How long the swap waits for an island that does not answer, in microseconds.
patience :: Int
patience = 400000

grab :: Window -> X ()
grab w = do
  settleNow
  focus w
  floating <- gets (M.member w . W.floating . windowset)
  if floating then moveAndSnap w else do
    available <- slots
    origin <- pointerPosition
    free <- gets (isNothing . dragging)
    case (lookup (Tile w) available, origin) of
      (Just source, Just (ox, oy)) | free -> do
        latest <- io $ newIORef Nothing
        sent <- io $ newIORef (0, Nothing)
        waits <- io $ newIORef False
        now <- io getPOSIXTime
        let token = show (floor (now * 1000000) :: Integer)
            places = (Tile w, source) : filter ((/= Tile w) . fst) available
            box (Rectangle a b width height) = [show a, show b, show width, show height]
            tell (spot@(x, y), (_, rect)) = do
              at <- io getPOSIXTime
              io $ writeIORef sent (at, Just spot)
              carry (unwords (["carry", token, show x, show y] ++ box source ++ box rect))
            -- A fast mouse reports a thousand times a second, and each report
            -- is a file the island has to read again. Pass on at most one every
            -- 6 ms, about a frame at 165 Hz, and the latest once that time is
            -- over: the pointer may have stopped there.
            pass place = do
              at <- io getPOSIXTime
              (before, said) <- io $ readIORef sent
              waiting <- io $ readIORef waits
              let rest = before + 0.006 - at
              when (said /= Just (fst place)) $
                if rest <= 0 then tell place else when (not waiting) $ do
                  io $ writeIORef waits True
                  conf <- ask
                  io . void . forkIO $ threadDelay (min 6000 (ceiling (rest * 1000000))) >> postAction conf late
            late = do
              io $ writeIORef waits False
              active <- (== Just "carry") <$> logMode
              when active $ io (readIORef latest) >>= mapM_ pass
            motion x y = do
              lastMove <- io $ readIORef latest
              when (isNothing lastMove && max (abs (x - ox)) (abs (y - oy)) >= 6) $ setMode "carry"
              active <- (== Just "carry") <$> logMode
              when (active && fmap fst lastMove /= Just (x, y)) $ do
                let target@(other, _) = nearest x y places
                io $ writeIORef latest (Just ((x,y), target))
                -- A new target goes out at once.
                (if fmap (fst . snd) lastMove /= Just other then tell else pass) ((x, y), target)
            release = do
              active <- (== Just "carry") <$> logMode
              lastMove <- io $ readIORef latest
              -- A delayed report must not go out after the end of the grab.
              io $ writeIORef latest Nothing
              when (not active && isJust lastMove) $ carry "return-tile"
              when active $ do
                exitMode
                let still other rect = (\now' -> lookup (Tile w) now' == Just source && lookup other now' == Just rect) <$> slots
                there <- maybe (pure False) (uncurry still . snd) lastMove
                case lastMove of
                  Just (_, (other, rect)) | there -> do
                    when (other /= Tile w) $ do
                      XS.put . Landing $ Just (token, still other rect >>= \yes -> when yes . atOnce w $ windows (bring w other))
                      conf <- ask
                      io . void . forkIO $ threadDelay patience >> postAction conf (settle token)
                    -- The island covers the place and says so (_CARRY_COVERED). The
                    -- window then moves there under the cover, before the drop lands.
                    carry ("land " ++ token)
                  _ -> carry "return-tile"
        mouseDrag motion release
      _ -> pure ()
