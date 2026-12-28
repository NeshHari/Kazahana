{-# LANGUAGE FlexibleInstances, MultiParamTypeClasses #-}

-- | The layouts. Each one makes a small tree that says how the screen is cut up, so
-- all of them resize with the same keys and the mouse, stack downwards on a tall
-- screen, and keep their tiles in good shape however many there are. Only
-- 'freeEnds' runs in X; the rest is arithmetic, and tests/check/Tiles.hs tests it.
module Custom.MyTiles
  ( Tiles (..), Kind (..), Tree (..), Pull (..), Seen (..),
    tiles, arrange, answer,
  )
where

import Data.List (maximumBy, minimumBy)
import Data.Map.Strict qualified as M
import Data.Maybe (fromMaybe)
import Data.Ord (comparing)
import XMonad hiding (Tall)
import XMonad.Layout.BinarySpacePartition qualified as BSP
import XMonad.Layout.ResizableTile (MirrorResize (..))
import XMonad.StackSet qualified as W
import XMonad.Util.Invisible (Invisible (..))
import XMonad.Util.Types (Direction2D (..))

-- | Tall: the main window and a stack. Middle: the main window between two stacks.
-- BSP: a new window halves the focused one. Grid: all the same size. Pair: the
-- main window and one other, the rest hidden. Strip: side by side in a row wider
-- than the screen, which scrolls.
data Kind = Tall | Middle | BSP | Grid | Pair | Strip
  deriving (Show, Read, Eq, Ord, Enum, Bounded)

data Tiles a = Tiles
  { kind :: Kind,
    mains :: Int,                 -- ^ how many windows are in the main place
    sizes :: M.Map Path Rational, -- ^ what was resized
    tree :: Maybe Tree,           -- ^ BSP's
    aside :: Bool,                -- ^ the main window on the other side
    turned :: Bool,               -- ^ cut in the other direction
    place :: Rational,            -- ^ Pair: which one is beside the main. Strip: how far along
    seen :: Invisible Maybe (Seen a)
  }
  deriving (Show, Read)

-- | The last run of the layout: the area, the windows, and the index of the focused one.
data Seen a = Seen {area :: Rectangle, wins :: [a], at :: Int}

-- | A fork puts its two sides next to each other (across) or one below the other.
-- share is that of the first side, and back puts the first side last.
data Tree = Leaf | Fork {across :: Bool, back :: Bool, share :: Rational, one, two :: Tree}
  deriving (Show, Read, Eq)

tiles :: Kind -> Tiles a
tiles k = Tiles k 1 M.empty Nothing False False 1 (I Nothing)

-- | The mouse has dragged the right (R) or lower (D) edge of the tile at this point
-- by this many pixels.
data Pull = Pull (Position, Position) Direction2D Int

instance Message Pull

---------------------------------------------------------------- The cuts

type Path = [Int]

data Way = Beside | Below deriving (Eq, Show)

-- | A cut, with its parts from left to right or from top to bottom: the key its
-- size is stored under, its weight, and what is in it.
data Plan = Win Int | Nobody | Cut Way Path [(Int, Rational, Plan)]

slices :: Way -> Rectangle -> [Rational] -> [Rectangle]
slices way (Rectangle x y w h) parts = zipWith part ends (drop 1 ends)
  where
    len = toRational (if way == Beside then w else h)
    ends = map (\p -> round (len * p / sum parts)) (scanl (+) 0 parts) :: [Int]
    part a b
      | way == Beside = Rectangle (x + fromIntegral a) y (fromIntegral (b - a)) h
      | otherwise = Rectangle x (y + fromIntegral a) w (fromIntegral (b - a))

spots :: Rectangle -> Plan -> [(Int, Rectangle)]
spots r (Win i) = [(i, r)]
spots _ Nobody = []
spots r (Cut way _ kids) = concat (zipWith (\s (_, _, p) -> spots s p) (slices way r [w | (_, w, _) <- kids]) kids)

-- | The cuts on the way down to a window: the length of each, its parts, and the
-- part the window is in.
data Step = Step {way_ :: Way, path_ :: Path, long :: Dimension, parts_ :: [(Int, Rational)], nth :: Int}

steps :: Int -> Rectangle -> Plan -> [Step]
steps i r (Cut way path kids) = case [(n, s, p) | (n, s, (_, _, p)) <- zip3 [0 ..] (slices way r [w | (_, w, _) <- kids]) kids, holds p] of
  (n, s, p) : _ -> Step way path (if way == Beside then rect_width r else rect_height r) [(k, w) | (k, w, _) <- kids] n : steps i s p
  [] -> []
  where
    holds (Win j) = i == j
    holds Nobody = False
    holds (Cut _ _ ks) = or [holds p | (_, _, p) <- ks]
steps _ _ _ = []

---------------------------------------------------------------- The layouts

-- | The cuts for n windows, with the focus on number here.
plan :: Tiles a -> Rectangle -> Int -> Int -> Plan
plan t r n here = case kind t of
  Tall -> top [(0, 1, column mainOnes), (1, 1, stack others)]
  Middle
    | null left', not roomy -> top [(0, 2, column mainOnes), (1, 1, stack right')]
    | otherwise -> top [(2, 1, stack left'), (0, 2, column mainOnes), (1, 1, stack right')]
  Pair -> top [(0, 1, \_ _ -> Win 0), (1, 1, \_ _ -> Win (beside t n here))]
  Grid -> grid even' [] r [0 .. n - 1]
  BSP -> forks (grown t r n)
  Strip -> Nobody
  where
    m = max 1 (min (n - 1) (mains t))
    mainOnes = [0 .. m - 1]
    others = [m .. n - 1]
    (right', left') = splitAt ((length others + 1) `div` 2) others
    roomy = aspect r >= 2
    way = if (rect_width r >= rect_height r) /= turned t then Beside else Below
    weigh path k usual = fromMaybe usual (M.lookup (path ++ [k]) (sizes t))
    -- The first cut. Its parts choose their columns by their original size, so that
    -- resizing never moves a window to another column.
    top kids =
      let sized = [(k, weigh [] k u, f) | (k, u, f) <- (if aside t then reverse else id) kids]
       in Cut way [] [(k, w, f [k] s) | ((k, w, f), s) <- zip sized (slices way r [u | (_, u, _) <- if aside t then reverse kids else kids])]
    column is path _ = rows path is
    stack is path s = if null is then Nobody else grid tidy path s is
    -- As many columns as suit the space. Those with fewer windows come first, so
    -- that the first window never gets the smallest tile.
    grid suits path s is =
      let count = length is
          best = maximumBy (comparing (\c -> (suits s count c, negate c))) [1 .. count]
          (each, more) = count `divMod` best
          deal _ [] = []
          deal c xs = let (a, b) = splitAt (each + fromEnum (c >= best - more)) xs in a : deal (c + 1) b
       in Cut Beside path (order [(c, weigh path c 1, rows (path ++ [c]) col) | (c, col) <- zip [0 ..] (deal (0 :: Int) is)])
    order = if aside t && kind t == Grid then reverse else id
    rows path is = Cut Below path [(k, weigh path k 1, Win i) | (k, i) <- zip [0 ..] is]

aspect :: Rectangle -> Rational
aspect (Rectangle _ _ w h) = toRational w / toRational (max 1 h)

-- | How well c columns suit a stack of n windows: one column is best, as long as its
-- windows are neither too low nor much wider than high.
tidy :: Rectangle -> Int -> Int -> Rational
tidy (Rectangle _ _ w h) n c = minimum [1, wide / 480, high / 240, 4.2 * high / wide]
  where
    wide = toRational w / fromIntegral c
    high = max 1 (toRational h / fromIntegral (rowsIn n c))

-- | The same for a grid: tiles a little wider than high, and few empty places.
even' :: Rectangle -> Int -> Int -> Rational
even' (Rectangle _ _ w h) n c = negate (if shape > 1 then shape else 1 / shape) - 0.2 * fromIntegral (c * rowsIn n c - n)
  where shape = toRational w / fromIntegral c / max 1 (toRational h / fromIntegral (rowsIn n c)) / 1.5

rowsIn :: Int -> Int -> Int
rowsIn n c = (n + c - 1) `div` c

-- | Pair: the focused window goes beside the main one. If the main one has the focus,
-- the last window there stays.
beside :: Tiles a -> Int -> Int -> Int
beside t n here = if here > 0 then here else max 1 (min (n - 1) (round (place t)))

---------------------------------------------------------------- BSP's tree

leaves :: Tree -> Int
leaves Leaf = 1
leaves f = leaves (one f) + leaves (two f)

-- | The tree, or an even one if it was made for another number of windows.
grown :: Tiles a -> Rectangle -> Int -> Tree
grown t r n = case tree t of
  Just known | leaves known == n -> known
  _ -> halves r n

-- | Halves of halves, each cut the way that leaves better shapes.
halves :: Rectangle -> Int -> Tree
halves r n
  | n <= 1 = Leaf
  | otherwise = Fork wide False (fromIntegral a / fromIntegral n) (halves r1 a) (halves r2 (n - a))
  where
    a = n `div` 2
    part = fromIntegral a / fromIntegral n
    wide = worst True <= worst False
    (r1, r2) = split wide part r
    -- How far the worse of the two parts is from 4:3.
    worst way = let (x, y) = split way part r in max (off (aspect x)) (off (aspect y))
    off shape = let x = shape * 3 / 4 in max x (1 / max (1 / 100) x)

split :: Bool -> Rational -> Rectangle -> (Rectangle, Rectangle)
split wide s r = case slices (if wide then Beside else Below) r [s, 1 - s] of
  [r1, r2] -> (r1, r2)
  _ -> (r, r)

-- | A window that closes gives its room to its neighbour, and a new one halves the
-- window that had the focus. If the halves would be too small to read, all windows
-- are laid out anew.
follow :: Eq a => Tiles a -> Rectangle -> [a] -> Tree
follow t r now = case (tree t, seen t) of
  -- As many as before: moved, or another tab of the same tile came up.
  (Just known, _) | leaves known == length now -> known
  (Just known, I (Just s)) | leaves known == length (wins s), length now > 0 -> insert was kept (foldl without known gone)
    where
      gone = reverse [i | (i, w) <- zip [0 ..] (wins s), w `notElem` now]
      kept = filter (`elem` now) (wins s)
      -- The index of the window that had the focus, without the closed ones.
      was = length (filter (`elem` now) (take (at s) (wins s)))
  _ -> grown t r (length now)
  where
    without tr i = if leaves tr > 1 then dropLeaf i tr else tr
    insert here had tr = case [(i, w) | (i, w) <- zip [0 ..] now, w `notElem` had] of
      _ | null had -> halves r (length now)
      [] -> if leaves tr == length now then tr else halves r (length now)
      (i, w) : _ ->
        let leaf = if i == here + 1 then here else min i (leaves tr - 1)
            room = fromMaybe r (lookup leaf (spots r (forks tr)))
            wide = rect_width room >= rect_height room
            small = if wide then rect_width room < 560 else rect_height room < 360
         in if small then halves r (length now) else insert here (before w had) (grow leaf wide tr)
    before w had = let (a, b) = break (== w) now in [x | x <- a, x `elem` had] ++ w : [x | x <- b, x `elem` had]
    grow _ wide Leaf = Fork wide False (1 / 2) Leaf Leaf
    grow i wide f
      | i < leaves (one f) = f {one = grow i wide (one f)}
      | otherwise = f {two = grow (i - leaves (one f)) wide (two f)}

dropLeaf :: Int -> Tree -> Tree
dropLeaf _ Leaf = Leaf
dropLeaf i f
  | i < n = if n == 1 then two f else f {one = dropLeaf i (one f)}
  | otherwise = if leaves (two f) == 1 then one f else f {two = dropLeaf (i - n) (two f)}
  where n = leaves (one f)

forks :: Tree -> Plan
forks = go [] 0
  where
    go _ i Leaf = Win i
    go path i (Fork a b s l l') = Cut (if a then Beside else Below) path (sides b [(0, s, go (path ++ [0]) i l), (1, 1 - s, go (path ++ [1]) (i + leaves l) l')])
    sides b = if b then reverse else id

-- | Changes across, back and share of the fork at this path.
atFork :: Path -> ((Bool, Bool, Rational) -> (Bool, Bool, Rational)) -> Tree -> Tree
atFork _ _ Leaf = Leaf
atFork [] f (Fork a b s l l') = let (a', b', s') = f (a, b, s) in Fork a' b' s' l l'
atFork (0 : p) f t = t {one = atFork p f (one t)}
atFork (_ : p) f t = t {two = atFork p f (two t)}

---------------------------------------------------------------- Laying out

-- | Places the windows, and returns the layout with what it has to remember. The two
-- Bools are the answer of 'freeEnds', which matters only to Strip.
arrange :: Eq a => (Bool, Bool) -> Tiles a -> Rectangle -> W.Stack a -> ([(a, Rectangle)], Tiles a)
arrange free t r st = (placed, t' {seen = I (Just (Seen r ws here))})
  where
    ws = W.integrate st
    here = length (W.up st)
    n = length ws
    t' = case kind t of
      BSP -> t {tree = Just (follow t r ws)}
      Pair | n > 1 -> t {place = fromIntegral (beside t n here)}
      Strip -> t {place = along t r n here}
      _ -> t
    placed
      | n == 1 = [(w, r) | w <- ws]
      | kind t == Strip = [(w, s) | (w, s) <- zip ws (strip t' r n), shows' s]
      | otherwise = [(w, s) | (i, s) <- spots r (plan t' r n here), Just w <- [M.lookup i (M.fromList (zip [0 ..] ws))]]
    -- A window may stick out past an end of the screen only where no other screen
    -- begins and nothing is on the edge.
    shows' s = let (a, b) = ends r; (c, d) = ends s in (c >= a - 2 || fst free) && (d <= b + 2 || snd free)
    ends (Rectangle x y w h) = if lies t r then (toInteger x, toInteger x + toInteger w) else (toInteger y, toInteger y + toInteger h)

-- | Strip: whether it runs from left to right.
lies :: Tiles a -> Rectangle -> Bool
lies t r = (rect_width r >= rect_height r) /= turned t

-- | Strip: the share of the screen one window gets.
wide1 :: Tiles a -> Rectangle -> Rational
wide1 t r = fromMaybe (if aspect r >= 2 then 1 / 3 else 1 / 2) (M.lookup [0] (sizes t))

-- | Strip: scroll only as far as it takes to show the focused window.
along :: Tiles a -> Rectangle -> Int -> Int -> Rational
along t r n here
  | whole <= 1 = (whole - 1) / 2
  | otherwise = max 0 (min (whole - 1) (max (first + s - 1) (min first (place t))))
  where
    s = wide1 t r
    whole = fromIntegral n * s
    first = fromIntegral here * s

strip :: Tiles a -> Rectangle -> Int -> [Rectangle]
strip t r@(Rectangle x y w h) n = [part (edge i) (edge (i + 1)) | i <- [0 .. n - 1]]
  where
    len = toRational (if lies t r then w else h)
    edge i = round (len * (fromIntegral i * wide1 t r - place t)) :: Int
    part a b
      | lies t r = Rectangle (x + fromIntegral a) y (fromIntegral (b - a)) h
      | otherwise = Rectangle x (y + fromIntegral a) w (fromIntegral (b - a))

---------------------------------------------------------------- Messages

-- | The keys always resize the focused window.
answer :: Tiles a -> SomeMessage -> Maybe (Tiles a)
answer t m
  | Just Shrink <- fromMessage m = fits (resize Beside (-step))
  | Just Expand <- fromMessage m = fits (resize Beside step)
  | Just MirrorShrink <- fromMessage m = fits (resize Below (-step))
  | Just MirrorExpand <- fromMessage m = fits (resize Below step)
  | Just (IncMasterN d) <- fromMessage m, kind t `elem` [Tall, Middle] = Just t {mains = max 1 (mains t + d)}
  | Just BSP.Rotate <- fromMessage m = if kind t == BSP then parent (\(a, b, s) -> (not a, b, s)) else Just t {turned = not (turned t), sizes = M.empty}
  | Just BSP.Swap <- fromMessage m = if kind t == BSP then parent (\(a, b, s) -> (a, not b, s)) else Just t {aside = not (aside t)}
  | Just (BSP.ExpandTowardsBy d by) <- fromMessage m, kind t == BSP = fits (edge d by)
  | Just (BSP.ShrinkFromBy d by) <- fromMessage m, kind t == BSP = fits (edge d (-by))
  | Just BSP.Equalize <- fromMessage m = Just t {sizes = M.empty, tree = Nothing}
  | Just (Pull p d by) <- fromMessage m = fits (pull p d by)
  | otherwise = Nothing
  where
    step = 3 / 100
    known = case seen t of
      I (Just s) | length (wins s) > 1 -> Just s
      _ -> Nothing
    route i s = steps i (area s) (plan t (area s) (length (wins s)) (at s))

    -- Not if it would leave a window too small to use.
    fits new = do
      t' <- new
      s <- known
      let sizesOf x = [q | (_, q) <- spots (area s) (plan x (area s) (length (wins s)) (at s))]
          less now before least = now < least && now < before
          bad = or [less (rect_width b) (rect_width a) 160 || less (rect_height b) (rect_height a) 100 | (a, b) <- zip (sizesOf t) (sizesOf t')]
      if kind t /= Strip && bad then Nothing else Just t'

    resize way by
      | kind t == Strip = known >>= \s -> if lies t (area s) == (way == Beside) then thicker s by else Nothing
      | otherwise = do
          s <- known
          here <- pick [x | x <- route (at s) s, way_ x == way, length (parts_ x) > 1]
          let ps = map snd (parts_ here)
              old = ps !! nth here / sum ps
              new = clamp (length ps) (old + by)
              rest = (1 - new) / (1 - old)
          Just (keep here [if i == nth here then new else p / sum ps * rest | (i, p) <- zip [0 ..] ps])

    thicker s by = Just t {sizes = M.insert [0] (max 0.2 (min 1 (wide1 t (area s) + by))) (sizes t)}

    -- The mouse moves one edge, so only the two tiles beside it change.
    pull p d by
      | d `notElem` [R, D] = Nothing
      | kind t == Strip = known >>= \s -> thicker s (fromIntegral by / toRational (max 1 (if lies t (area s) then rect_width (area s) else rect_height (area s))))
      | otherwise = do
          s <- known
          i <- pick [i | (i, q) <- spots (area s) (plan t (area s) (length (wins s)) (at s)), p `inside` q]
          here <- pick [x | x <- route i s, way_ x == (if d == R then Beside else Below), nth x + 1 < length (parts_ x)]
          Just (between here (nth here) (fromIntegral by / toRational (max 1 (long here))))

    -- BSP's own keys move an edge of the focused window, outwards or inwards.
    edge d by = do
      s <- known
      let way = if d `elem` [L, R] then Beside else Below
          later = d `elem` [R, D]
      here <- pick [x | x <- route (at s) s, way_ x == way, if later then nth x == 0 else nth x == 1]
      Just (between here 0 (if later then by else -by))

    between here i by =
      let ps = map ((/ sum (map snd (parts_ here))) . snd) (parts_ here)
          (a, b) = (ps !! i, ps !! (i + 1))
          least = min (min a b) (1 / fromIntegral (3 * length ps))
          a' = max least (min (a + b - least) (a + by))
       in keep here [if j == i then a' else if j == i + 1 then a + b - a' else p | (j, p) <- zip [0 ..] ps]

    keep here ps
      | kind t == BSP = t {tree = atFork (path_ here) (\(a, b, _) -> (a, b, sum [p | ((0, _), p) <- zip (parts_ here) ps])) <$> tree t}
      | otherwise = t {sizes = M.union (M.fromList [(path_ here ++ [k], p) | ((k, _), p) <- zip (parts_ here) ps]) (sizes t)}

    parent f = do
      s <- known
      here <- pick (route (at s) s)
      Just t {tree = atFork (path_ here) f <$> tree t}

    clamp n x = max (min 0.1 (1 / fromIntegral (2 * n))) (min (1 - fromIntegral (n - 1) * min 0.1 (1 / fromIntegral (2 * n))) x)
    -- The innermost cut that will do.
    pick xs = if null xs then Nothing else Just (last xs)
    inside (px, py) (Rectangle x y w h) = px >= x && px < x + fromIntegral w && py >= y && py < y + fromIntegral h

instance (Eq a, Typeable a) => LayoutClass Tiles a where
  description = show . kind
  doLayout t r st = do
    free <- if kind t == Strip then freeEnds (lies t r) r else pure (False, False)
    pure (fmap Just (arrange free t r st))
  pureMessage = answer

-- | Whether a row may run past the start and the end of this area: not onto another
-- screen, nor under something on the edge, such as the island's strip.
freeEnds :: Bool -> Rectangle -> X (Bool, Bool)
freeEnds flat r = do
  all' <- gets (map (screenRect . W.screenDetail) . W.screens . windowset)
  let mine = minimumBy (comparing (\s -> if within s then 0 else 1 :: Int)) (all' ++ [r])
      (from, to) = ends r
      (first, end) = ends mine
      next side = or [touches (sides mine) (sides s) && side (ends s) | s <- all', s /= mine]
  pure (from - first < 46 && not (next ((<= first) . snd)), end - to < 46 && not (next ((>= end) . fst)))
  where
    span' a l = (toInteger a, toInteger a + toInteger l)
    ends (Rectangle x y w h) = if flat then span' x w else span' y h
    sides (Rectangle x y w h) = if flat then span' y h else span' x w
    touches (a, b) (c, d) = a < d && c < b
    within s = fst (ends s) <= fst (ends r) && snd (ends s) >= snd (ends r) && fst (sides s) <= fst (sides r) && snd (sides s) >= snd (sides r)
