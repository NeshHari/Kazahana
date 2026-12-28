-- | Other layouts on some workspaces: on "two" only tabs and two halves, on "three" always a grid.
-- M-Space goes round those there.
--
-- In lib/Custom/MyLayouts.hs, with the other imports and in place of the line that begins the same:
--
-- > import PerPlace (perPlace)
-- > lone (perPlace choice)
--
-- Keys: none of its own
module PerPlace (perPlace) where

import Custom.MyTiles
import XMonad hiding (Tall)
import XMonad.Layout.LayoutModifier (ModifiedLayout)
import XMonad.Layout.PerWorkspace (PerWorkspace, onWorkspace)
import XMonad.Layout.Renamed
import XMonad.Layout.Simplest

perPlace :: LayoutClass l Window => l Window -> PerWorkspace (Choose (ModifiedLayout Rename Simplest) Tiles) (PerWorkspace Tiles l) Window
perPlace others = onWorkspace "two" (renamed [Replace "Tabs"] Simplest ||| tiles Pair) (onWorkspace "three" (tiles Grid) others)
