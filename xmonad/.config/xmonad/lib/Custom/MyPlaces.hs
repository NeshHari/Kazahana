-- | Places for a floating window: halves and quarters of the screen, the next edge,
-- the middle. They line up with the tiles and stay clear of the strip.
module Custom.MyPlaces
  ( snap,
    centre,
    movingMode,
    dropAt,
    spotAt,
    previewSpot,
    previewStarts,
    roomHere,
    tileOn,
    fraction,
    insetPart,
    -- for tests
    Spot,
    Side (..),
    next,
    placed,
    spotOf,
  )
where

import Control.Monad (guard)
import Custom.MyBar (myBarRoom)
import Custom.MyChords
import Custom.MyLayoutRoom (topRoom)
import Custom.MyDesk (Json (Flag, Object))
import Custom.MyDesk qualified as Json (Json (Whole))
import Custom.MyIsland (tell)
import Data.List (find)
import Data.Map.Strict qualified as M
import Data.Maybe (catMaybes, fromMaybe)
import Data.Ratio ((%))
import XMonad
import XMonad.River (windowRect)
import XMonad.StackSet qualified as W
import XMonad.Util.Types (Direction2D (..))

-- | A place along one axis: all of it, or a share at its start or its end.
data Side = Whole | Start Rational | End Rational deriving (Eq, Show)

-- | Across, and down.
type Spot = (Side, Side)

-- | Where an arrow moves a window. First to a half, with the same arrow again to two
-- thirds, then a third. Another arrow across that makes a quarter, and the opposite
-- arrow goes back.
next :: Direction2D -> Maybe Spot -> Spot
next way was = case way of
  L -> (toStart (snd' /= Whole) fst', snd')
  R -> (toEnd (snd' /= Whole) fst', snd')
  U -> (fst', toStart (fst' /= Whole) snd')
  D -> (fst', toEnd (fst' /= Whole) snd')
  where
    (fst', snd') = fromMaybe (Whole, Whole) was
    toStart other s = case s of
      Start share -> Start (after share)
      End _ | other -> Whole
      _ -> Start (1 / 2)
    toEnd other s = case s of
      End share -> End (after share)
      Start _ | other -> Whole
      _ -> End (1 / 2)
    after share
      | share == 1 / 2 = 2 / 3
      | share == 2 / 3 = 1 / 3
      | otherwise = 1 / 2

-- | The pixels of a spot in this area, with the gap of the tiles between two spots.
placed :: Rectangle -> Spot -> Rectangle
placed (Rectangle x y w h) (across, down) = Rectangle x' y' w' h'
  where
    (x', w') = along x w across
    (y', h') = along y h down
    along from len s = case s of
      Whole -> (from, len)
      Start share -> (from, part share len)
      End share -> let l = part share len in (from + fromIntegral (len - l), l)
    part share len = max 1 (round (share * fromIntegral len) - gap `div` 2)

gap :: Dimension
gap = 14

-- | The spot a window is in. A few pixels off still count, as some programs round
-- their own size.
spotOf :: Rectangle -> Rectangle -> Maybe Spot
spotOf area r = find (near r . placed area) [(a, b) | a <- sides, b <- sides]
  where
    sides = Whole : [s share | share <- [1 / 2, 2 / 3, 1 / 3], s <- [Start, End]]
    near (Rectangle a b c d) (Rectangle a' b' c' d') = and (zipWith close (map fromIntegral [a, b] ++ map fromIntegral [c, d]) (map fromIntegral [a', b'] ++ map fromIntegral [c', d']))
    close p q = abs (p - q) <= (8 :: Int)

-- | The room for windows on the screen in use: without the strip, and with the same
-- gap at the edges as the tiles.
roomHere :: X Rectangle
roomHere = gets (W.current . windowset) >>= roomOn

roomOn :: W.Screen WorkspaceId (Layout Window) Window ScreenId ScreenDetail -> X Rectangle
roomOn s = inset <$> bare s
  where
    -- MyLayouts gives the tiles 30 at the sides and 10 above and below, and each 7 more.
    inset (Rectangle x y w h) = Rectangle (x + 37) (y + 17) (w - min w 74) (h - min h 34)

-- | Where a tile alone on that screen is: MyAir gives a narrow screen less at the
-- sides, and MyLone keeps a window on a very wide one in the middle.
tileOn :: W.Screen WorkspaceId (Layout Window) Window ScreenId ScreenDetail -> X Rectangle
tileOn s = alone . inset <$> bare s
  where
    inset (Rectangle x y w h) = let side = min 30 (w `div` 64) + 7 in Rectangle (x + fromIntegral side) (y + 17) (w - min w (2 * side)) (h - min h 34)
    alone (Rectangle x y w h) | w >= 2 * h = let w' = 3 * h `div` 2 in Rectangle (x + fromIntegral ((w - w') `div` 2)) y w' h
    alone r = r

-- | The screen without the strip.
bare :: W.Screen WorkspaceId (Layout Window) Window ScreenId ScreenDetail -> X Rectangle
bare s = do
  let ws = W.workspace s
      one = W.Stack (0 :: Int) [] []
  (rects, _) <- runLayout (W.Workspace (W.tag ws) (topRoom myBarRoom Full) (Just one)) (screenRect (W.screenDetail s))
  pure (case rects of (_, r) : _ -> r; [] -> screenRect (W.screenDetail s))

-- | Pixels as fractions of the screen, which is how xmonad stores a floating window.
fraction :: Rectangle -> Rectangle -> W.RationalRect
fraction (Rectangle sx sy sw sh) (Rectangle x y w h) =
  W.RationalRect (fromIntegral (x - sx) % fromIntegral sw) (fromIntegral (y - sy) % fromIntegral sh) (fromIntegral w % fromIntegral sw) (fromIntegral h % fromIntegral sh)

-- | The first place of a scratchpad: these shares of the room's width and height,
-- centred at its top.
insetPart :: Rational -> Rational -> X W.RationalRect
insetPart w h = do
  Rectangle x y rw rh <- roomHere
  screen <- gets (screenRect . W.screenDetail . W.current . windowset)
  -- On a screen on its side a share of the width meant for a wide one would leave a strip.
  let share = if rw < rh then min (19 / 20) (w * 16 / 9) else w
      w' = round (share * fromIntegral rw); h' = round (h * fromIntegral rh)
  pure (fraction screen (Rectangle (x + fromIntegral ((rw - w') `div` 2)) y w' h'))

putAt :: Window -> Rectangle -> X ()
putAt w r = do
  screen <- gets (screenRect . W.screenDetail . W.current . windowset)
  windows (W.float w (fraction screen r))

snapTo :: Spot -> Window -> X ()
snapTo spot w = roomHere >>= \room -> putAt w (placed room spot)

-- | Drops a window on a spot of this screen, which may not be the one it came from.
dropAt :: (ScreenId, Spot) -> Window -> X ()
dropAt (sid, spot) w = gets (find ((== sid) . W.screen) . W.screens . windowset) >>= \there -> whenJust there $ \s -> do
  room <- roomOn s
  windows $ W.focusWindow w . W.float w (fraction (screenRect (W.screenDetail s)) (placed room spot)) . W.shiftWin (W.tag (W.workspace s)) w

-- | M-C and an arrow: to that half of the screen.
snap :: Direction2D -> X ()
snap way = withFocused $ \w -> do
  room <- roomHere
  floats <- gets (M.member w . W.floating . windowset)
  at <- windowRect w
  snapTo (next way (guard floats >> at >>= spotOf room)) w

-- | To the middle, without resizing it.
centre :: X ()
centre = withFocused $ \w -> do
  Rectangle x y rw rh <- roomHere
  at <- windowRect w
  whenJust at $ \(Rectangle _ _ ww wh) ->
    let w' = min ww rw; h' = min wh rh
     in putAt w (Rectangle (x + fromIntegral ((rw - w') `div` 2)) (y + fromIntegral ((rh - h') `div` 2)) w' h')

-- | M-C-m: move and size the window with the keys, until Escape or Enter.
movingMode :: X ()
movingMode =
  chords
    "Move and size"
    Stay
    [ Chord "h" "Left" (by (-step) 0 0 0),
      Chord "j" "Down" (by 0 step 0 0),
      Chord "k" "Up" (by 0 (-step) 0 0),
      Chord "l" "Right" (by step 0 0 0),
      Chord "S-h" "Narrower" (by 0 0 (-step) 0),
      Chord "S-j" "Taller" (by 0 0 0 step),
      Chord "S-k" "Shorter" (by 0 0 0 (-step)),
      Chord "S-l" "Wider" (by 0 0 step 0),
      Chord "<Left>" "To the next edge" (edge L),
      Chord "<Down>" "To the next edge" (edge D),
      Chord "<Up>" "To the next edge" (edge U),
      Chord "<Right>" "To the next edge" (edge R),
      Chord "c" "To the middle" centre
    ]
  where
    step = 40

by :: Int -> Int -> Int -> Int -> X ()
by dx dy dw dh = withFocused $ \w -> do
  Rectangle sx sy sw sh <- gets (screenRect . W.screenDetail . W.current . windowset)
  at <- windowRect w
  whenJust at $ \(Rectangle x y ww wh) -> do
    let w' = clamp 120 (fromIntegral sw) (fromIntegral ww + dw)
        h' = clamp 80 (fromIntegral sh) (fromIntegral wh + dh)
        -- Always leave enough of it on the screen to grab.
        x' = clamp (fromIntegral sx - w' + 80) (fromIntegral sx + fromIntegral sw - 80) (fromIntegral x + dx)
        y' = clamp (fromIntegral sy) (fromIntegral sy + fromIntegral sh - 80) (fromIntegral y + dy)
    putAt w (Rectangle (fromIntegral x') (fromIntegral y') (fromIntegral w') (fromIntegral h'))
  where
    clamp low high = max low . min high

-- | Up to the next edge in that direction, of the room or of another window.
edge :: Direction2D -> X ()
edge way = withFocused $ \w -> do
  room <- roomHere
  others <- gets (filter (/= w) . W.index . windowset) >>= fmap catMaybes . mapM windowRect
  at <- windowRect w
  whenJust at $ \r -> putAt w (towards way room others r)

towards :: Direction2D -> Rectangle -> [Rectangle] -> Rectangle -> Rectangle
towards way area others r@(Rectangle x y w h) = case way of
  L -> r {rect_x = fromMaybe x (most (filter (< x) (startX area : map ((+ g) . endX) level)))}
  R -> r {rect_x = maybe x (subtract (fromIntegral w)) (least (filter (> endX r) (endX area : map (subtract g . startX) level)))}
  U -> r {rect_y = fromMaybe y (most (filter (< y) (startY area : map ((+ g) . endY) above)))}
  D -> r {rect_y = maybe y (subtract (fromIntegral h)) (least (filter (> endY r) (endY area : map (subtract g . startY) above)))}
  where
    g = fromIntegral gap
    startX = rect_x
    endX q = rect_x q + fromIntegral (rect_width q)
    startY = rect_y
    endY q = rect_y q + fromIntegral (rect_height q)
    level = filter (\q -> startY q < endY r && y < endY q) others
    above = filter (\q -> startX q < endX r && x < endX q) others
    most qs = if null qs then Nothing else Just (maximum qs)
    least qs = if null qs then Nothing else Just (minimum qs)

-- | The spot for a window dropped with the pointer here: the half at an edge of the
-- screen, the quarter near a corner, the whole screen at the top.
spotAt :: Rectangle -> (Position, Position) -> Maybe Spot
spotAt (Rectangle sx sy sw sh) (px, py)
  | left || right = Just (side, if py < sy + corner sh then Start half else if py >= sy + len sh - corner sh then End half else Whole)
  | top = Just (Whole, Whole)
  | bottom = Just (Whole, End half)
  | otherwise = Nothing
  where
    half = 1 / 2
    len = fromIntegral
    corner l = len (l `div` 5)
    left = px <= sx + 4
    right = px >= sx + len sw - 5
    top = py <= sy + 4
    bottom = py >= sy + len sh - 5
    side = if left then Start half else End half

-- | Tells the island where a dragged window would land: nowhere yet, on a spot, or,
-- with Nothing, that the drag is over.
previewStarts :: X ()
previewStarts = io (tell "_SNAP" (Object [("drag", Flag True)]))

previewSpot :: Maybe (ScreenId, Spot) -> X ()
previewSpot Nothing = io (tell "_SNAP" (Object []))
previewSpot (Just (sid, spot)) = gets (find ((== sid) . W.screen) . W.screens . windowset) >>= \there -> whenJust there $ \s -> do
  Rectangle x y w h <- (`placed` spot) <$> roomOn s
  io (tell "_SNAP" (Object [("drag", Flag True), ("x", whole x), ("y", whole y), ("w", whole w), ("h", whole h)]))
  where
    whole :: (Integral a) => a -> Json
    whole = Json.Whole . toInteger
