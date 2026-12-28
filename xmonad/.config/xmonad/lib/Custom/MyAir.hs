{-# LANGUAGE FlexibleInstances, LambdaCase, MultiParamTypeClasses, TupleSections #-}

-- | Gaps, as in XMonad.Layout.Spacing, but from the fourth window on they get
-- smaller. They take the same messages, so M-C-S-h, j, k and l change them.
module Custom.MyAir (air, Air, dress, Dress) where

import Custom.MyAccent (accentNow)
import Custom.MyDecorations (myTabConfig)
import Data.List (nub)
import Data.Maybe (fromMaybe)
import XMonad
import XMonad.Layout.Decoration (DecorationMsg (..))
import XMonad.Layout.LayoutModifier
import XMonad.Layout.Spacing (Border (..), SpacingModifier (..))
import XMonad.StackSet qualified as W
import XMonad.Util.Invisible (Invisible (..))

-- | At the edges of the screen, and around each tile.
data Air a = Air Border Border deriving (Show, Read)

air :: Border -> Border -> l a -> ModifiedLayout Air l a
air edge each = ModifiedLayout (Air edge each)

instance Eq a => LayoutModifier Air a where
  -- The sides are meant for a screen 1920 wide. A narrower one has less to give.
  modifyLayout (Air (Border t b right' left') _) ws r = runLayout ws (less (Border t b (side right') (side left')) r)
    where side x = x * min 1920 (toInteger (rect_width r)) `div` 1920

  pureModifier (Air _ (Border t b right' left')) _ st wrs = ([(w, if w `elem` W.integrate' st then less each s else s) | (w, s) <- wrs], Nothing)
    where
      count = length (nub (map snd wrs))
      part x = round (fromIntegral x * max 0.4 (min 1 (1 - 0.085 * fromIntegral (count - 3))) :: Double)
      each = Border (part t) (part b) (part right') (part left')

  pureMess (Air edge each) m = case fromMessage m of
    Just (ModifyScreenBorder f) -> Just (Air (f edge) each)
    Just (ModifyWindowBorder f) -> Just (Air edge (f each))
    _ -> Nothing

-- | A rectangle without this border. It keeps at least one pixel.
less :: Border -> Rectangle -> Rectangle
less (Border t b right' left') (Rectangle x y w h) = Rectangle (x + fromIntegral l) (y + fromIntegral u) (cut w (l + max 0 right')) (cut h (u + max 0 b))
  where
    (l, u) = (max 0 left', max 0 t)
    cut long off = fromIntegral (max 1 (toInteger long - off))

-- | xmonad saves a layout together with the colours of its tabs. After a change of
-- theme or accent this gives them the new ones, the next time they are laid out. It
-- keeps the accent they have now.
newtype Dress a = Dress (Invisible Maybe String) deriving (Show, Read)

dress :: l Window -> ModifiedLayout Dress l Window
dress = ModifiedLayout (Dress (I Nothing))

instance LayoutModifier Dress Window where
  modifyLayoutWithUpdate (Dress (I worn)) ws r = do
    accent <- accentNow
    let give l = handleMessage l (SomeMessage (SetTheme (myTabConfig accent)))
        run l = (\(wrs, new) -> (wrs, Just (fromMaybe l new))) <$> runLayout ws {W.layout = l} r
        done = Just (Dress (I (Just accent)))
    if worn == Just accent
      then (,Nothing) <$> runLayout ws r
      else give (W.layout ws) >>= \case
        Just l -> (,done) <$> run l
        -- Tabs only take a theme once they have been laid out with a window.
        Nothing -> do
          first <- run (W.layout ws)
          maybe (pure Nothing) give (snd first) >>= maybe (pure (first, Nothing)) (fmap (,done) . run)
