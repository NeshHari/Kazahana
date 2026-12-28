{-# LANGUAGE FlexibleInstances, MultiParamTypeClasses #-}

-- | A window alone on its workspace, or several as tabs of one tile. On a very
-- wide screen it is centred and kept narrow enough to read. M-S-h and M-S-l make
-- it narrower and wider on any screen; M-f gives it the whole width.
module Custom.MyLone (lone, Lone) where

import Data.List (nub)
import XMonad
import XMonad.Layout.LayoutModifier
import XMonad.Util.Invisible (Invisible (..))

-- | The share of the width chosen with the keys, if any, and the share in use while
-- a window is alone.
data Lone a = Lone (Maybe Rational) (Invisible Maybe Rational)
  deriving (Show, Read)

lone :: l a -> ModifiedLayout Lone l a
lone = ModifiedLayout (Lone Nothing (I Nothing))

instance LayoutModifier Lone a where
  pureModifier (Lone chosen _) r@(Rectangle x y w h) _ wrs
    | [one] <- nub (map snd wrs), one == r = ([(win, middle) | (win, _) <- wrs], Just (Lone chosen (I (Just part))))
    | otherwise = (wrs, Just (Lone chosen (I Nothing)))
    where
      part = case chosen of
        Just p -> p
        -- 3:2 on a screen at least twice as wide as it is high.
        Nothing | w >= 2 * h -> 1.5 * toRational h / toRational w
                | otherwise -> 1
      w' = min w (round (toRational w * part))
      middle = Rectangle (x + fromIntegral ((w - w') `div` 2)) y w' h

  pureMess (Lone _ (I (Just now))) m = case fromMessage m of
    Just Shrink -> Just (to (now - 0.04))
    Just Expand -> Just (to (now + 0.04))
    Nothing -> Nothing
    where to p = let p' = max 0.3 (min 1 p) in Lone (Just p') (I (Just p'))
  pureMess _ _ = Nothing
