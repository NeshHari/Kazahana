{-# LANGUAGE FlexibleInstances, MultiParamTypeClasses #-}

-- | Resizing with the mouse, by dragging the gap between two tiles.
-- XMonad.Layout.BorderResize uses the borders, which are only two pixels wide.
-- Here it is the whole gap, and the layout is told which edge moves.
module Custom.MyEdges (edges, Edges) where

import Control.Monad (forM, unless, when)
import Data.IORef
import Data.List (nubBy, partition)
import Data.Map.Strict qualified as M
import Data.Maybe (listToMaybe)
import Data.Set qualified as S
import XMonad
import XMonad.Layout.LayoutModifier
import XMonad.River (afterLayout, pointerPosition)
import XMonad.StackSet qualified as W
import XMonad.Util.Cursor
import XMonad.Util.ExtensibleState qualified as XS
import XMonad.Util.Invisible (Invisible (..))
import XMonad.Util.Types (Direction2D (..))
import XMonad.Util.XUtils (createInputWindow, deleteWindows)
import Custom.MyTiles (Pull (..))

-- | A gap to drag: its input window, the window whose edge it is, whether that is
-- the right (R) or the lower one (D), and where.
data Edge = Edge {feels :: Window, whose :: Window, which :: Direction2D, spot :: Rectangle}

newtype Edges a = Edges (Invisible Maybe [Edge]) deriving (Show, Read)

-- | How often the tiles have been laid out, and where they are.
data Laid = Laid !Int !(M.Map Window Rectangle)

instance ExtensionClass Laid where initialValue = Laid 0 M.empty

edges :: l Window -> ModifiedLayout Edges l Window
edges = ModifiedLayout (Edges (I (Just [])))

instance LayoutModifier Edges Window where
  redoLayout (Edges (I had)) r stack wrs = do
    let tiles = nubBy (\a b -> snd a == snd b) [t | t@(w, s) <- wrs, w `elem` W.integrate' stack, touches s]
        wanted = gaps tiles
        (across, down) = partition ((== R) . which) (concat had)
    there <- gets (S.fromList . W.allWindows . windowset)
    -- Worked out at once: it is only read while an edge is dragged, and until then each layout would stay in
    -- memory for the next. Windows that have closed are left out.
    XS.modify' (\(Laid n known) -> Laid (n + 1) (M.union (M.fromList wrs) (M.restrictKeys known there)))
    now <- (++) <$> reuse across [g | g@(_, R, _) <- wanted] <*> reuse down [g | g@(_, D, _) <- wanted]
    pure ([(feels e, spot e) | e <- now] ++ wrs, Just (Edges (I (Just now))))
    where
      touches (Rectangle x _ w _) = x < rect_x r + fromIntegral (rect_width r) && x + fromIntegral w > rect_x r

  handleMess (Edges (I (Just now))) m
    | Just SurfaceClicked {ev_window = hit} <- fromMessage m = do
        whenJust (listToMaybe [e | e <- now, feels e == hit]) hold
        pure Nothing
    | Just (_ :: LayoutMessages) <- fromMessage m = do
        deleteWindows (map feels now)
        pure (Just (Edges (I (Just []))))
  handleMess _ _ = pure Nothing

-- | Moves the input windows there are to where they are needed now, and creates
-- or deletes the difference.
reuse :: [Edge] -> [(Window, Direction2D, Rectangle)] -> X [Edge]
reuse had wanted = do
  deleteWindows (map feels (drop (length wanted) had))
  forM (zip (map (Just . feels) had ++ repeat Nothing) wanted) $ \(old, (w, d, s)) -> do
    win <- maybe (createInputWindow (if d == R then xC_sb_h_double_arrow else xC_sb_v_double_arrow) s) pure old
    pure (Edge win w d s)

-- | The gap between each tile and its neighbour to the right or below.
gaps :: [(Window, Rectangle)] -> [(Window, Direction2D, Rectangle)]
gaps tiles = concat [across ++ down | (w, a) <- tiles, (_, b) <- tiles, a /= b, let across = beside w a b; down = below w a b]
  where
    beside w (Rectangle ax ay aw ah) (Rectangle bx by _ bh)
      | gap >= 0, gap <= 40, bottom > top = [(w, R, Rectangle (bx - gap - over) top (fromIntegral (gap + 2 * over)) (fromIntegral (bottom - top)))]
      | otherwise = []
      where
        gap = bx - ax - fromIntegral aw
        over = thick gap
        top = max ay by
        bottom = min (ay + fromIntegral ah) (by + fromIntegral bh)
    below w (Rectangle ax ay aw ah) (Rectangle bx by bw _)
      | gap >= 0, gap <= 40, end > start = [(w, D, Rectangle start (by - gap - over) (fromIntegral (end - start)) (fromIntegral (gap + 2 * over)))]
      | otherwise = []
      where
        gap = by - ay - fromIntegral ah
        over = thick gap
        start = max ax bx
        end = min (ax + fromIntegral aw) (bx + fromIntegral bw)
    -- At least ten pixels to aim at.
    thick gap = max 0 ((11 - gap) `div` 2)

-- | The edge follows the pointer. The distance is measured from where the edge
-- really is, and sent only once per layout, so that it never runs ahead.
hold :: Edge -> X ()
hold e = pointerPosition >>= \from -> whenJust from $ \(x0, y0) -> do
  Laid _ first <- XS.get
  whenJust (M.lookup (whose e) first) $ \start -> do
    sent <- io (newIORef (-1))
    aim <- io (newIORef Nothing)
    let far (Rectangle x y w h) = if which e == R then x + fromIntegral w else y + fromIntegral h
        go final = do
          Laid n now <- XS.get
          before <- io (readIORef sent)
          target <- io (readIORef aim)
          case (target, M.lookup (whose e) now) of
            (Just _, _) | n == before -> when final (afterLayout (go False))
            (Just to, Just r@(Rectangle x y w h)) -> do
              let by = to - far r
              unless (by == 0) $ do
                io (writeIORef sent n)
                tellIt (Pull (x + fromIntegral (w `div` 2), y + fromIntegral (h `div` 2)) (which e) (fromIntegral by))
            _ -> pure ()
        move x y = do
          io (writeIORef aim (Just (far start + (if which e == R then x - x0 else y - y0))))
          go False
    mouseDrag move (go True)
  where
    -- To its workspace, whichever screen shows it.
    tellIt p = do
      set <- gets windowset
      let there = [W.workspace s | s <- W.screens set, whose e `elem` W.integrate' (W.stack (W.workspace s))]
      mapM_ (sendMessageWithNoRefresh p) there
      when (not (null there)) refresh
