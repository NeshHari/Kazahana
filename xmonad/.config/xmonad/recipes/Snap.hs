-- | Floating windows that snap: the window moves until it touches the next one, or the edge of the
-- screen. With Shift only that side of it grows.
--
-- In xmonad.hs, with the other imports and in the list `parts`:
--
-- > import Snap (snapPart)
-- > snapPart,
--
-- Keys: M-M1-h, j, k and l move it, M-M1-S-h, j, k and l make it larger
module Snap (snapPart) where

import Custom.MyPart
import Data.Map.Strict qualified as M
import XMonad
import XMonad.Actions.FloatSnap
import XMonad.StackSet qualified as W

snapPart :: Part
snapPart =
  (part "snap")
    { binds =
        concat
          [ [("M-M1-" ++ key, floating' (snapMove way Nothing)), ("M-M1-S-" ++ key, floating' (snapGrow way Nothing))]
          | (key, way) <- [("h", L), ("j", D), ("k", U), ("l", R)]
          ]
    }
  where
    -- FloatSnap would make a tile float, which is easy to do by mistake.
    floating' act = withFocused $ \w -> gets (M.member w . W.floating . windowset) >>= \is -> if is then act w else pure ()
