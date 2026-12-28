-- | Tests the layouts as pure functions: on many screens, with zero to twelve
-- windows and after any series of actions, every window has a place, none
-- overlaps another, and none leaves the screen. tests/check/w-layouts runs it.
module Main (main) where

import Control.Monad (unless)
import Custom.MyTiles
import Data.List (mapAccumL)
import System.Exit (exitFailure)
import XMonad hiding (Tall)
import XMonad.Layout.BinarySpacePartition qualified as BSP
import XMonad.Layout.ResizableTile (MirrorResize (..))
import XMonad.StackSet qualified as W
import XMonad.Util.Types (Direction2D (..))

screens :: [Rectangle]
screens = [Rectangle 0 46 w (h - 46) | (w, h) <- [(1920, 1080), (1080, 1920), (3440, 1440), (5120, 1440), (1280, 800), (2560, 1600)]] ++ [Rectangle 1920 (-300) 1366 768]

kinds :: [Kind]
kinds = [minBound .. maxBound]

-- | The windows as a stack, with the one at this index focused.
stackOf :: Int -> [Int] -> W.Stack Int
stackOf i ws = case splitAt (i `mod` length ws) ws of
  (a, w : b) -> W.Stack w (reverse a) b
  _ -> error "no windows"

------------------------------------------------------------ What has to hold

-- | What is wrong with an arrangement, if anything.
wrong :: Kind -> Rectangle -> W.Stack Int -> [(Int, Rectangle)] -> [String]
wrong k r st placed =
  ["a window has two places" | dup (map fst placed)]
    ++ ["a window has no place" | k `notElem` [Pair, Strip], length placed /= n]
    ++ ["Pair shows " ++ show (length placed) | k == Pair, length placed /= min 2 n]
    ++ ["the window in use is not there" | W.focus st `notElem` map fst placed]
    ++ ["the main window is not there" | k /= Strip, take 1 (W.integrate st) /= [w | (w, _) <- placed, Just w == lookupFirst]]
    ++ ["two lie on each other" | (i, (_, a)) <- zip [0 :: Int ..] placed, (_, b) <- drop (i + 1) placed, meet a b]
    ++ ["one is outside" | (w, s) <- placed, k /= Strip || w == W.focus st, not (within s)]
    ++ ["one is far too small: " ++ show s | (_, s@(Rectangle _ _ w h)) <- placed, w < 40 || h < 30]
  where
    n = length (W.integrate st)
    lookupFirst = case W.integrate st of w : _ -> Just w; [] -> Nothing
    dup xs = or [x `elem` drop (i + 1) xs | (i, x) <- zip [0 ..] xs]
    within s = let (a, b, c, d) = ends s; (e, f, g, h) = ends r in a >= e - 1 && b >= f && c <= g + 1 && d <= h + 1
    meet a b = let (x, y, x', y') = ends a; (u, v, u', v') = ends b in x < u' && u < x' && y < v' && v < y'

ends :: Rectangle -> (Int, Int, Int, Int)
ends (Rectangle x y w h) = (fromIntegral x, fromIntegral y, fromIntegral x + fromIntegral w, fromIntegral y + fromIntegral h)

------------------------------------------------------------ Whatever is done

-- | Pseudo-random numbers, the same on every run.
numbers :: Int -> [Int]
numbers = map (`div` 65536) . drop 1 . iterate (\x -> (x * 1103515245 + 12345) `mod` 2147483648)

-- | One action: resize, rotate, open, close or swap a window, or restart, which
-- keeps only the saved state.
act :: Rectangle -> (Tiles Int, [Int], Int) -> (Int, Int) -> (Tiles Int, [Int], Int)
act r (t, ws, i) (what, how) = case what `mod` 17 of
  0 -> told Shrink
  1 -> told Expand
  2 -> told MirrorShrink
  3 -> told MirrorExpand
  4 -> told (IncMasterN (how `mod` 3 - 1))
  5 -> told BSP.Rotate
  6 -> told BSP.Swap
  7 -> told (BSP.ExpandTowardsBy (dirs !! (how `mod` 4)) 0.05)
  8 -> told (BSP.ShrinkFromBy (dirs !! (how `mod` 4)) 0.05)
  9 -> told (Pull (rect_x r + fromIntegral (how `mod` fromIntegral (rect_width r)), rect_y r + fromIntegral (how * 7 `mod` fromIntegral (rect_height r))) (if even how then R else D) (how `mod` 400 - 200))
  10 -> (saved t, ws, i)
  11 | length ws < 12 -> let (a, b) = splitAt (i + 1) ws in (t, a ++ [maximum ws + 1] ++ b, i + 1)
  12 | length ws > 1 -> let ws' = take i ws ++ drop (i + 1) ws in (t, ws', min i (length ws' - 1))
  13 | length ws > 2 -> let ws' = drop 1 ws in (t, ws', max 0 (i - 1))
  14 -> let j = how `mod` length ws in (t, swap i j ws, j)
  15 -> told BSP.Equalize
  _ -> (t, ws, how `mod` length ws)
  where
    dirs = [L, R, U, D]
    told m = (maybe t id (answer t (SomeMessage m)), ws, i)
    swap a b xs = [if n == a then xs !! b else if n == b then xs !! a else x | (n, x) <- zip [0 ..] xs]

saved :: Tiles Int -> Tiles Int
saved t = case reads (show t) of
  [(t', "")] -> t'
  _ -> error "a layout cannot be read back"

-- | Lays the windows out, and returns the layout's new state too.
draw :: Rectangle -> (Tiles Int, [Int], Int) -> ((Tiles Int, [Int], Int), [(Int, Rectangle)])
draw r (t, ws, i) = let (placed, t') = arrange (True, True) t r (stackOf i ws) in ((t', ws, i), placed)

story :: Kind -> Rectangle -> Int -> [String]
story k r seed = concat (snd (mapAccumL go (tiles k, [1 .. 1 + seed `mod` 9], 0) (zip3 [0 :: Int ..] things (drop 1 things))))
  where
    things = take 60 (numbers (seed * 7919 + fromEnum k))
    go s (n, a, b) =
      let s1@(_, ws, i) = act r s (a, b)
          (s2, placed) = draw r s1
          again = snd (draw r (let (t', ws', i') = s2 in (saved t', ws', i')))
       in (s2, [show k ++ " " ++ size r ++ " story " ++ show seed ++ " step " ++ show n ++ ": " ++ w | w <- wrong k r (stackOf i ws) placed ++ ["after a restart it is different" | again /= placed]])

size :: Rectangle -> String
size (Rectangle _ _ w h) = show w ++ "x" ++ show h

------------------------------------------------------------ At the start

-- | Switching tabs in a tile replaces one window with another for the layout.
-- Nothing may move.
tabbed :: Rectangle -> Int -> [String]
tabbed r n = ["BSP moves with " ++ show n ++ " when a tab comes up" | map snd placed /= map snd placed']
  where
    ((t, ws, i), placed) = foldl (\(s, _) thing -> draw r (act r s thing)) (draw r (tiles BSP, [1], 0)) (replicate (n - 1) (11, 0) ++ [(1, 0), (6, 0)])
    placed' = snd (draw r (t, take i ws ++ [99] ++ drop (i + 1) ws, i))

fresh :: Kind -> Rectangle -> Int -> Int -> [String]
fresh k r n i = [show k ++ " " ++ size r ++ " with " ++ show n ++ ", " ++ show (i + 1) ++ " in use: " ++ w | w <- wrong k r st placed ++ more]
  where
    st = stackOf i [1 .. n]
    ((t, _, _), placed) = draw r (tiles k, [1 .. n], i)
    room (Rectangle _ _ w h) = toInteger w * toInteger h
    main' = [room s | (1, s) <- placed]
    more =
      ["one is smaller than the main window should allow" | k `elem` [Tall, Middle, Pair], n > 1, any ((> maximum (0 : main')) . room . snd) placed]
        ++ ["the grid is uneven" | k == Grid, let a = map (room . snd) placed, maximum a > 2 * minimum a + 9000]
        ++ ["there is a hole" | k `elem` [Tall, BSP, Grid], sum (map (room . snd) placed) /= room r]
        ++ ["too narrow to read: " ++ size s | k /= Strip, n <= 6, (_, s) <- placed, rect_width s < 300 || rect_height s < 170]
        ++ [what ++ " did nothing good" | n > 1, (what, m, f) <- [("wider", SomeMessage Expand, rect_width), ("narrower", SomeMessage Shrink, neg . rect_width), ("taller", SomeMessage MirrorExpand, rect_height), ("lower", SomeMessage MirrorShrink, neg . rect_height)], Just t' <- [answer t m], let ((_, _, _), then') = draw r (t', [1 .. n], i), Just a <- [lookup (i + 1) placed], Just b <- [lookup (i + 1) then'], f b <= f a]
    neg x = 100000 - x

-- | A dragged edge moves exactly as far as the mouse, and nothing on the far side
-- of the screen moves with it.
pulled :: Kind -> Rectangle -> Int -> [String]
pulled k r n =
  [ show k ++ " " ++ size r ++ " with " ++ show n ++ ": pulled 60 to the " ++ show d ++ ", window " ++ show w ++ "'s edge went " ++ show moved
    | (w, s@(Rectangle x y sw sh)) <- placed,
      d <- [R, D],
      by <- [60, -60],
      let (_, _, a, b) = ends s,
      let (_, _, e, f) = ends r,
      if d == R then a < e - 2 else b < f - 2,
      Just t' <- [answer t (SomeMessage (Pull (x + fromIntegral (sw `div` 2), y + fromIntegral (sh `div` 2)) d by))],
      Just s' <- [lookup w (snd (draw r (t', [1 .. n], 0)))],
      let (_, _, a', b') = ends s',
      let moved = if d == R then a' - a else b' - b,
      abs (moved - by) > 2
  ]
  where ((t, _, _), placed) = draw r (tiles k, [1 .. n], 0)

-- Calls the layout's real code for an empty workspace, which must work without a display.
emptyCase :: Kind -> Rectangle -> IO [String]
emptyCase k r = do
  let ws = W.Workspace "empty" (tiles k :: Tiles Int) Nothing
  ((placed, _), _) <- runX (error "empty layout asked for the display") (error "empty layout asked for state") (runLayout ws r)
  pure [show k ++ " " ++ size r ++ " placed a window on an empty workspace" | not (null placed)]

-- Move focus through a whole stack and back, carrying the layout along.
-- Both ends of Strip are blocked here, as on a screen between two others.
walk :: Kind -> Rectangle -> Int -> [String]
walk k r n = map ((show k ++ " " ++ size r ++ " with " ++ show n ++ ": ") ++) problems
  where
    ws = [1 .. n]
    start = stackOf 0 ws
    down = take (n + 1) (iterate W.focusDown' start)
    back = take (n + 1) (iterate W.focusUp' (last down))
    journey = down ++ tail back
    step t st =
      let (placed, next) = arrange (False, False) t r st
          (x, y, right, bottom) = ends r
          outside s = let (a, b, c, d) = ends s in a < x || b < y || c > right || d > bottom
       in (next, wrong k r st placed
            ++ ["outside a closed edge: " ++ show s | (_, s) <- placed, outside s]
            ++ ["unknown window" | (w, _) <- placed, w `notElem` ws])
    problems =
      ["focus skipped a window" | map W.focus down /= ws ++ [1]]
        ++ ["the return trip changed the order" | back /= reverse down || any ((/= ws) . W.integrate) journey]
        ++ concat (snd (mapAccumL step (tiles k) journey))

main :: IO ()
main = do
  let extra = [Rectangle (-800) 0 800 600, Rectangle 0 (-1600) 720 1600, Rectangle 0 0 3840 2160]
      cases = [(k, r) | k <- kinds, r <- screens ++ extra]
  emptyChecks <- mapM (uncurry emptyCase) cases
  let walks = concat emptyChecks ++ concat [walk k r n | (k, r) <- cases, n <- [1 .. 12]]
      new = concat [tabbed r n | r <- screens, n <- [2 .. 9]] ++ concat [fresh k r n i | k <- kinds, r <- screens, n <- [1 .. 12], i <- [0 .. n - 1]]
      long = concat [story k r s | k <- kinds, r <- screens, s <- [1 .. 60]]
      mouse = concat [pulled k r n | k <- filter (/= Strip) kinds, r <- screens, n <- [2 .. 6]]
  mapM_ putStrLn (take 25 walks ++ take 25 new ++ take 25 long ++ take 25 mouse)
  putStrLn (show (length kinds) ++ " layouts on " ++ show (length screens) ++ " screens: " ++ show (length new) ++ " bad pictures, " ++ show (length long) ++ " in stories of 60 steps, " ++ show (length mouse) ++ " with the mouse")
  putStrLn (show (length cases) ++ " layout and screen pairs, zero to twelve windows, " ++ show (length walks) ++ " focus or geometry errors")
  unless (null walks && null new && null long && null mouse) exitFailure
