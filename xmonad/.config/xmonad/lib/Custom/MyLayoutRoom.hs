{-# LANGUAGE DeriveAnyClass #-}
{-# LANGUAGE MultiParamTypeClasses #-}
{-# LANGUAGE TypeSynonymInstances #-}

-- | Room for the island's strip at the top or left of the screen. It is in pixels,
-- because the strip is equally high on every screen. ToggleStruts turns it on and
-- off, as it does for avoidStruts.
module Custom.MyLayoutRoom (Pixels, TopRoom, topRoom, setRail) where

import Control.Monad (when)
import XMonad
import XMonad.Hooks.ManageDocks (ToggleStruts (..))
import XMonad.Layout.LayoutModifier
import XMonad.River (setBarStrip)
import XMonad.StackSet qualified as W
import XMonad.Util.ExtensibleState qualified as XS

-- | Whether the strip is at the left. The island says so, and it is kept over M-q.
newtype Rail = Rail Bool deriving (Read, Show)
instance ExtensionClass Rail where
  initialValue = Rail False
  extensionType = PersistentExtension

setRail :: Bool -> X ()
setRail side = do
  Rail old <- XS.get
  if old == side then pure () else XS.put (Rail side) >> refresh

type Pixels = Int

data TopRoom a = TopRoom Bool Pixels deriving (Read, Show)

instance LayoutModifier TopRoom a where
  -- Only at the edge of the screen, so that a layout inside another one does not
  -- take it off twice.
  modifyLayout (TopRoom on room) wsp (Rectangle x y w h) = do
    screens <- gets (map (screenRect . W.screenDetail) . W.screens . windowset)
    Rail side <- XS.get
    let edges = [(sx,sy) | on, Rectangle sx sy sw sh <- screens, inside x sx sw, inside y sy sh]
        left = maximum (x : [sx + fromIntegral room | (sx,_) <- edges, side])
        top = maximum (y : [sy + fromIntegral room | (_,sy) <- edges, not side])
    -- Windows that are put away go into the strip, so tell the compositor where it is.
    when on (if side then setBarStrip 0 (fromIntegral room) else setBarStrip (fromIntegral room) 0)
    runLayout wsp (Rectangle left top (w - min w (fromIntegral (left - x))) (h - min h (fromIntegral (top - y))))
    where
      inside p from len = p >= from && p < from + fromIntegral len
  pureMess (TopRoom on room) message
    | Just ToggleStruts <- fromMessage message = Just (TopRoom (not on) room)
    | otherwise = Nothing

topRoom :: Pixels -> l a -> ModifiedLayout TopRoom l a
topRoom = ModifiedLayout . TopRoom True
