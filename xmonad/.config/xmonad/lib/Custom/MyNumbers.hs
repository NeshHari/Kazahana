{-# LANGUAGE FlexibleInstances, MultiParamTypeClasses, UndecidableInstances #-}

-- | The numbers of a layout: how many main windows, and their share of the screen.
-- Other modules cannot read these fields of a layout, so a layout that should show
-- them is wrapped in `numbered`:
--
-- > numbered (ResizableTall 1 (3 / 100) (1 / 2) [])
--
-- and the island gets {"main": 1, "share": 0.5} with the workspace. The layouts in
-- MyTiles are not wrapped; this is for a layout of XMonad's own that you add.
module Custom.MyNumbers (numbered, Numbered, HasNumbers (..), numbersIn) where

import Data.IORef
import XMonad
import XMonad.Layout.ResizableTile (ResizableTall (..))
import XMonad.Layout.ThreeColumns (ThreeCol (..))
import XMonad.StackSet qualified as W

newtype Numbered l a = Numbered (l a) deriving (Read, Show)

numbered :: l a -> Numbered l a
numbered = Numbered

class HasNumbers l where numbers :: l a -> [(String, Double)]

instance HasNumbers ResizableTall where numbers (ResizableTall n _ share _) = main' n share

instance HasNumbers Tall where numbers (Tall n _ share) = main' n share

instance HasNumbers ThreeCol where
  numbers (ThreeCol n _ share) = main' n share
  numbers (ThreeColMid n _ share) = main' n share

main' :: Int -> Rational -> [(String, Double)]
main' n share = [("main", fromIntegral n), ("share", fromRational share)]

newtype Ask = Ask (IORef [(String, Double)])

instance Message Ask

instance (LayoutClass l a, HasNumbers l) => LayoutClass (Numbered l) a where
  runLayout (W.Workspace t (Numbered l) st) r = fmap (fmap Numbered) <$> runLayout (W.Workspace t l st) r
  handleMessage (Numbered l) m
    | Just (Ask ref) <- fromMessage m = Nothing <$ io (writeIORef ref (numbers l))
    | otherwise = fmap Numbered <$> handleMessage l m
  description (Numbered l) = description l

-- | The numbers of a workspace's layout; empty if it is not `numbered`.
numbersIn :: Layout Window -> X [(String, Double)]
numbersIn l = do
  ref <- io (newIORef [])
  _ <- handleMessage l (SomeMessage (Ask ref))
  io (readIORef ref)
