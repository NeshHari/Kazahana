{-# OPTIONS_GHC -Wno-missing-signatures #-}

-- | The layout hook. The layouts themselves are in MyTiles:
--
--   Tall    the main window, and the others in a stack beside it
--   BSP     a new window halves the one in use
--   Tabs    one window at a time
--   Middle  the main window between two stacks
--   Grid    all the same size
--   Pair    the main window and one other; the rest wait behind that one
--   Strip   side by side in a row that runs on past the screen
--
-- M-Space goes round the first three, M-M1-Space shows them all. The gaps are
-- here too.
module Custom.MyLayouts (myLayoutHook, layoutsPart, MAXIMISE (..)) where

import Control.Monad (when)
import Custom.MyAir (air, dress)
import Custom.MyCatppuccin (xwFocus)
import Custom.MyDecorations (Cut (..), myTabConfig)
import Custom.MyEdges (edges)
import Custom.MyFocus (deep)
import Custom.MyLone (lone)
import Custom.MyMax (MAXIMISE (..), maxRoom)
import Custom.MyPart
import Custom.MyRound (rounds)
import Custom.MyTiles
import XMonad hiding (Tall)
import XMonad.Layout.BoringWindows (boringWindows)
import XMonad.Layout.Minimize
import XMonad.Layout.MultiToggle
import XMonad.Layout.MultiToggle.Instances
import XMonad.Layout.NoBorders
import XMonad.Layout.Renamed
import XMonad.Layout.Simplest
import XMonad.Layout.Spacing (Border (..))
import XMonad.Layout.SubLayouts
import XMonad.Layout.Tabbed
import XMonad.Layout.WindowNavigation
import XMonad.StackSet qualified as W
import XMonad.Util.ExtensibleState qualified as XS

-- | The gaps in pixels: top, bottom, right, left. The sides are for a screen 1920
-- wide, a narrower one gets its share of them. Between two tiles there is twice
-- windowGap. M-C-S-h, j, k and l change them until xmonad ends.
screenGap, windowGap :: Border
screenGap = Border 10 10 30 30
windowGap = Border 7 7 7 7

-- | To add a layout, put it in this row. The picker (M-M1-Space) shows it after ours,
-- and M-Space reaches it among the first three, or change the 3 below. Give it a name
-- that no other has, with @renamed [Replace "Name"]@: one word, as the bar shows only
-- the last, and not Max, Full or Focus, which mean something else to the bar.
--
-- Each layout keeps its own sizes while another one is in use.
choice = tiles Tall ||| tiles BSP ||| renamed [Replace "Tabs"] Simplest ||| tiles Middle ||| tiles Grid ||| tiles Pair ||| tiles Strip

-- The modifiers wrap all layouts together, not each one, so that windows in tabs
-- stay in tabs when the layout changes. From the inside out: a window alone, the
-- gaps, tabs in a tile, dragging the edge between two tiles.
myLayout =
  renamed [KeepWordsRight 1] $
    maxRoom $
      configurableNavigation noNavigateBorders $
        dress $
          addTabs Cut (myTabConfig xwFocus) $
            edges $
              subLayout [] Simplest $
                air screenGap windowGap $
                  rounds 3 $
                    lone choice

-- Around that: maximised (M-f) and fullscreen (M-S-f), then deep focus (M-C-f, see
-- MyFocus). Outermost are the windows put away with M--, which get no room in any
-- layout and which M-j and M-k skip.
myLayoutHook =
  renamed [CutWordsLeft 1] $
    minimize $
      boringWindows $
        deep $
          smartBorders $
            mkToggle1 NOBORDERS $
              mkToggle (NBFULL ?? MAXIMISE ?? EOT) myLayout

-- | xmonad keeps each workspace's layout over M-q, with its gaps and sizes, so a new
-- number in this file would not show. If the layouts are written differently than at
-- the last start, every workspace begins with the new ones.
layoutsPart :: Part
layoutsPart = (part "layouts") {starts = look}
  where
    look = do
      now <- asks (layoutHook . config)
      Written before <- XS.get
      let written = plain (show now)
      when (before /= written) $ do
        XS.put (Written written)
        when (before /= "") $ do
          broadcastMessage ReleaseResources
          windows (W.mapLayout (const now))
    -- Without the colours, which are other ones after a change of theme.
    plain s = case break (== '#') s of
      (a, _ : more) -> a ++ plain (dropWhile (`elem` "0123456789abcdefABCDEF") more)
      (a, "") -> a

newtype Written = Written String deriving (Read, Show)

instance ExtensionClass Written where
  initialValue = Written ""
  extensionType = PersistentExtension
