-- | Where the arrows put a window: every step from every place, on a wide, a small
-- and an upright screen. Exits with 1 if one is wrong.
module Main (main) where

import Control.Monad (unless)
import Custom.MyPlaces
import System.Exit (exitFailure)
import XMonad
import XMonad.Util.Types (Direction2D (..))

main :: IO ()
main = do
  let areas = [Rectangle 37 63 1526 920, Rectangle 37 63 1206 720, Rectangle 1957 63 1006 1840]
      sides = Whole : [s f | f <- [1 / 2, 2 / 3, 1 / 3], s <- [Start, End]]
      spots = [(a, b) | a <- sides, b <- sides]
      inside (Rectangle x y w h) (Rectangle a b c d) =
        a >= x && b >= y && a + fromIntegral c <= x + fromIntegral w && b + fromIntegral d <= y + fromIntegral h
      right (Rectangle x _ w _) = x + fromIntegral w
      bad =
        [("known again", show (a, s)) | a <- areas, s <- spots, spotOf a (placed a s) /= Just s]
          ++ [("on the screen", show (a, s, way)) | a <- areas, s <- spots, way <- [L, R, U, D], not (inside a (placed a (next way (Just s))))]
          ++ [("there and back", show (go, home)) | (go, home) <- [(L, R), (R, L)], next home (Just (next go (Just (Whole, Start (1 / 2))))) /= (Whole, Start (1 / 2))]
          ++ [("three times round", show way) | way <- [L, R, U, D], let once = next way Nothing, iterate (next way . Just) once !! 3 /= once]
          ++ [("a gap like the tiles'", show a) | a <- areas, rect_x (placed a (End (1 / 2), Whole)) - right (placed a (Start (1 / 2), Whole)) /= 14]
          ++ [("the corner", show p) | (p, s) <- [((0, 0), (Start (1 / 2), Start (1 / 2))), ((0, 500), (Start (1 / 2), Whole)), ((1599, 999), (End (1 / 2), End (1 / 2))), ((800, 0), (Whole, Whole))], spotAt (Rectangle 0 0 1600 1000) p /= Just s]
          ++ [("in the middle", "") | spotAt (Rectangle 0 0 1600 1000) (800, 500) /= Nothing]
  unless (null bad) $ mapM_ (\(what, with) -> putStrLn (what ++ ": " ++ with)) (take 20 bad) >> exitFailure
