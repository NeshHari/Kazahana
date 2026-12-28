{-# LANGUAGE FlexibleInstances, MultiParamTypeClasses #-}

-- | M-f: the window alone, with the strip still visible, and M-f again to go back
-- to the layout. M-S-f is fullscreen, over the strip too.
module Custom.MyMax (MAXIMISE (..), maxRoom) where

import Custom.MyBar (myBarRoom)
import Custom.MyLayoutRoom (TopRoom, topRoom)
import XMonad
import XMonad.Hooks.ManageDocks (AvoidStruts, avoidStruts)
import XMonad.Layout.LayoutModifier (ModifiedLayout)
import XMonad.Layout.MultiToggle
import XMonad.Layout.NoBorders (noBorders)
import XMonad.Layout.Renamed

data MAXIMISE = MAXIMISE deriving (Read, Show, Eq)

instance Transformer MAXIMISE Window where
  transform MAXIMISE x k = k (renamed [Replace "Max"] (maxRoom (noBorders Full))) (const x)

-- Clear of everything on the edges: avoidStruts for windows that reserve room
-- themselves, such as another bar, and topRoom for the island's strip.
maxRoom :: LayoutClass l a => l a -> ModifiedLayout AvoidStruts (ModifiedLayout TopRoom l) a
maxRoom l = avoidStruts (topRoom myBarRoom l)
