{-# LANGUAGE GHC2021 #-}
{-# LANGUAGE FlexibleContexts #-}
-- | Every layout of xmonad-contrib with four real windows, and where it puts them.
module Main (main) where

import qualified Data.Map as M
import Data.Ratio ((%))
import Try
import XMonad
import qualified XMonad.StackSet as W
import XMonad.Layout.Accordion
import XMonad.Layout.AutoMaster
import XMonad.Layout.AvoidFloats
import XMonad.Layout.BinaryColumn
import XMonad.Layout.BinarySpacePartition (emptyBSP)
import qualified XMonad.Layout.BinarySpacePartition as BSP
import XMonad.Layout.BorderResize
import XMonad.Layout.BoringWindows (boringWindows, focusDown, markBoring)
import XMonad.Layout.ButtonDecoration
import XMonad.Layout.CenterMainFluid
import XMonad.Layout.CenteredIfSingle
import XMonad.Layout.CenteredMaster
import XMonad.Layout.CircleEx
import XMonad.Layout.Column
import XMonad.Layout.Columns (ColumnsLayout (Columns))
import XMonad.Layout.Combo
import XMonad.Layout.ComboP
import XMonad.Layout.Cross
import XMonad.Layout.Decoration (DefaultShrinker (..), Theme (..), shrinkText)
import qualified XMonad.Layout.DecorationEx as Ex
import XMonad.Layout.DecorationAddons (defaultThemeWithButtons)
import XMonad.Layout.DecorationMadness
import XMonad.Layout.Dishes
import XMonad.Layout.DragPane
import XMonad.Layout.DraggingVisualizer
import XMonad.Layout.Drawer
import XMonad.Layout.Dwindle (Dwindle (..), Chirality (..))
import qualified XMonad.Layout.Dwindle as Dw
import XMonad.Layout.DwmStyle
import XMonad.Layout.FixedAspectRatio
import XMonad.Layout.FixedColumn
import XMonad.Layout.FocusTracking
import XMonad.Layout.Fullscreen
import XMonad.Layout.Gaps
import XMonad.Layout.Grid
import qualified XMonad.Layout.GridVariants as GV
import XMonad.Layout.Groups.Examples (rowOfColumns, tallTabs)
import XMonad.Layout.Groups.Helpers (moveToGroupUp, splitGroup)
import XMonad.Layout.Groups.Wmii (wmii)
import XMonad.Layout.Hidden
import qualified XMonad.Layout.HintedGrid as HG
import qualified XMonad.Layout.HintedTile as HT
import XMonad.Layout.IM
import XMonad.Layout.IfMax
import XMonad.Layout.ImageButtonDecoration
import XMonad.Layout.IndependentScreens (countScreens)
import XMonad.Layout.LayoutBuilder
import XMonad.Layout.LayoutCombinators
import XMonad.Layout.LayoutHints
import XMonad.Layout.LayoutScreens
import XMonad.Layout.LimitWindows
import XMonad.Layout.MagicFocus
import XMonad.Layout.Magnifier (magnifier, maximizeVertical)
import XMonad.Layout.Master
import XMonad.Layout.Maximize
import XMonad.Layout.MessageControl
import XMonad.Layout.Minimize
import XMonad.Layout.Mosaic (mosaic)
import XMonad.Layout.MosaicAlt
import XMonad.Layout.MouseResizableTile
import XMonad.Layout.MultiColumns
import XMonad.Layout.MultiDishes
import XMonad.Layout.MultiToggle
import XMonad.Layout.MultiToggle.Instances
import XMonad.Layout.NoBorders
import XMonad.Layout.NoFrillsDecoration
import XMonad.Layout.OnHost
import XMonad.Layout.OneBig
import XMonad.Layout.PerScreen
import XMonad.Layout.PerWorkspace
import XMonad.Layout.PositionStoreFloat
import XMonad.Layout.Reflect
import XMonad.Layout.Renamed (Rename (Replace), renamed)
import XMonad.Layout.ResizableThreeColumns
import XMonad.Layout.ResizableTile
import XMonad.Layout.ResizeScreen
import XMonad.Layout.Roledex
import XMonad.Layout.ShowWName
import XMonad.Layout.SideBorderDecoration
import XMonad.Layout.SimpleDecoration (simpleDeco)
import XMonad.Layout.SimpleFloat
import XMonad.Layout.Simplest
import XMonad.Layout.SimplestFloat
import XMonad.Layout.SortedLayout
import XMonad.Layout.Spacing
import XMonad.Layout.Spiral
import XMonad.Layout.Square
import XMonad.Layout.StackTile
import XMonad.Layout.StateFull
import XMonad.Layout.Stoppable
import XMonad.Layout.SubLayouts
import XMonad.Layout.TabBarDecoration
import XMonad.Layout.Tabbed
import XMonad.Layout.TallMastersCombo hiding ((|||))
import XMonad.Layout.ThreeColumns
import XMonad.Layout.ToggleLayouts (ToggleLayout (ToggleLayout), toggleLayouts)
import XMonad.Layout.TrackFloating
import XMonad.Layout.TwoPane
import XMonad.Layout.TwoPanePersistent
import XMonad.Layout.VoidBorders
import XMonad.Layout.WindowArranger
import XMonad.Layout.WindowNavigation
import XMonad.Layout.WindowSwitcherDecoration
import XMonad.Layout.WorkspaceDir
import XMonad.Layout.ZoomRow
import XMonad.Util.Types
import System.Directory (getCurrentDirectory)

tall :: Tall a
tall = Tall 1 0.03 0.5

-- | A layout as it is, and one with an action applied to it.
is' :: (LayoutClass l Window, Read (l Window)) => String -> String -> l Window -> Try
is' m w l = tryIn l m w (pure ())

main :: IO ()
main = xmonad $ tryThem
  [ is' "Accordion" "stands" Accordion
  , is' "AutoMaster" "stands" (autoMaster 1 (1/100) Grid)
  , tryIn (avoidFloats Full) "AvoidFloats" "a floats, the rest keeps clear of it" (named "a" (\w -> windows (W.float w (W.RationalRect 0.5 0 0.5 0.5))))
  , is' "BinaryColumn" "stands" (BinaryColumn 1.0 32)
  , is' "BinarySpacePartition" "stands" emptyBSP
  , tryIn emptyBSP "BinarySpacePartition" "Rotate" (sendMessage BSP.Rotate)
  , tryIn emptyBSP "BinarySpacePartition" "Swap" (sendMessage BSP.Swap)
  , tryIn emptyBSP "BinarySpacePartition" "ExpandTowards R" (sendMessage (BSP.ExpandTowards R))
  , is' "BorderResize" "stands" (borderResize (windowArrange tall))
  , tryIn (boringWindows tall) "BoringWindows" "b is boring, focus goes past it" (named "b" (\w -> focus w >> markBoring) >> named "a" focus >> focusDown)
  , is' "ButtonDecoration" "bars with buttons" (buttonDeco shrinkText defaultThemeWithButtons tall)
  , is' "CenterMainFluid" "stands" (CenterMainFluid 1 0.03 0.5)
  , tryIn (centeredIfSingle 0.7 0.8 Grid) "CenteredIfSingle" "one alone" (mapM_ (`named` (windows . W.shiftWin "2")) ["b", "c", "d"])
  , is' "CenteredMaster" "stands" (centerMaster Grid)
  , is' "CenteredMaster" "topRightMaster" (topRightMaster Grid)
  , is' "CircleEx" "stands" circleEx
  , is' "Column" "stands" (Column 1.6)
  , is' "Columns" "stands" (Columns 1 [])
  , is' "Combo" "stands" (combineTwo (TwoPane 0.03 0.5) tall Full)
  , is' "ComboP" "a and the rest" (combineTwoP (TwoPane 0.03 0.5) tall Full (Title "a"))
  , is' "Cross" "stands" simpleCross
  , is' "DecorationEx" "dwm-like" (Ex.dwmStyleDeco shrinkText (Ex.themeEx def) tall)
  , is' "DecorationEx" "text tabs" (Ex.textTabbed shrinkText (Ex.themeEx def) Simplest)
  , is' "DecorationMadness" "circleSimpleDefault" circleSimpleDefault
  , is' "DecorationMadness" "floatTabbed" (floatTabbed shrinkText def)
  , is' "Dishes" "stands" (Dishes 2 (1/6))
  , is' "DragPane" "stands" (dragPane XMonad.Layout.DragPane.Horizontal 0.1 0.5)
  , is' "DraggingVisualizer" "stands" (draggingVisualizer tall)
  , is' "Drawer" "stands" (simpleDrawer 0.01 0.3 (Title "a") `onTop` tall)
  , is' "Dwindle" "stands" (Dwindle R Dw.CW 1.5 1.1)
  , is' "DwmStyle" "names" (dwmStyle shrinkText def tall)
  , is' "FixedAspectRatio" "stands" (fixedAspectRatio (0.5, 0.5) tall)
  , is' "FixedColumn" "stands" (FixedColumn 1 20 80 10)
  , is' "FocusTracking" "stands" (focusTracking tall)
  , tryIn (fullscreenFull tall) "Fullscreen" "AddFullscreen a" (named "a" (sendMessage . AddFullscreen))
  , tryIn (gaps [(U, 18), (R, 23)] tall) "Gaps" "stands" (pure ())
  , tryIn (gaps [(U, 18), (R, 23)] tall) "Gaps" "ToggleGaps" (sendMessage ToggleGaps)
  , is' "Grid" "stands" Grid
  , is' "GridVariants" "SplitGrid" (GV.SplitGrid GV.L 2 3 (2/3) (16/10) (5/100))
  , is' "Groups.Examples" "rowOfColumns" rowOfColumns
  , is' "Groups.Examples" "tallTabs" (tallTabs def)
  , tryIn (tallTabs def) "Groups.Helpers" "splitGroup" splitGroup
  , tryIn (tallTabs def) "Groups.Helpers" "splitGroup, then a goes up" (splitGroup >> moveToGroupUp False)
  , is' "Groups.Wmii" "stands" (wmii shrinkText def)
  , tryIn (hiddenWindows tall) "Hidden" "a hides" (named "a" hideWindow)
  , tryIn (hiddenWindows tall) "Hidden" "a hides and comes back" (named "a" hideWindow >> popOldestHiddenWindow)
  , is' "HintedGrid" "stands" (HG.Grid False)
  , is' "HintedTile" "stands" (HT.HintedTile 1 0.03 0.5 HT.TopLeft HT.Tall)
  , is' "IM" "a at the side" (withIM (1%7) (Title "a") Grid)
  , is' "IfMax" "at most four: Full, else Tall" (ifMax 3 Full Grid)
  , is' "ImageButtonDecoration" "bars with pictures" (imageButtonDeco shrinkText defaultThemeWithImageButtons tall)
  , try "IndependentScreens" "countScreens" (countScreens >>= \n -> note ("screens " ++ show (n :: Int)))
  , is' "LayoutBuilder" "stands" (layoutN 1 (relBox 0 0 0.5 1) (Just $ relBox 0 0 1 1) Simplest $ layoutAll (relBox 0.5 0 1 1) Grid)
  , is' "LayoutCombinators" "stands" (tall *//* Full)
  , is' "LayoutHints" "stands" (layoutHints tall)
  , tryIn tall "LayoutScreens" "two screens of one" (layoutScreens 2 (TwoPane 0.5 0.5))
  , tryIn tall "LayoutScreens" "rescreen, back" rescreen
  , is' "LimitWindows" "two of four" (limitWindows 2 tall)
  , tryIn (limitWindows 2 tall) "LimitWindows" "one more" (increaseLimit)
  , is' "MagicFocus" "stands" (magicFocus tall)
  , is' "Magnifier" "stands" (magnifier tall)
  , is' "Magnifier" "maximizeVertical" (maximizeVertical tall)
  , is' "Master" "mastered" (mastered 0.01 0.5 Grid)
  , tryIn (maximize tall) "Maximize" "c" (named "c" (sendMessage . maximizeRestore))
  , tryIn (Tall 1 0.03 0.5 ||| unEscape (mastered 0.01 0.5 Full)) "MessageControl" "NextLayout" (sendMessage NextLayout)
  , tryIn (minimize tall) "Minimize" "stands" (pure ())
  , is' "Mosaic" "stands" (mosaic 2 [3, 2])
  , is' "MosaicAlt" "stands" (MosaicAlt M.empty)
  , tryIn (MosaicAlt M.empty) "MosaicAlt" "a tall" (named "a" (sendMessage . tallWindowAlt))
  , is' "MouseResizableTile" "stands" mouseResizableTile
  , is' "MultiColumns" "stands" (multiCol [1] 2 0.01 (-0.25))
  , is' "MultiDishes" "stands" (MultiDishes 2 3 (1/6))
  , tryIn (mkToggle (single FULL) tall) "MultiToggle" "Toggle FULL" (sendMessage (Toggle FULL))
  , tryIn (mkToggle (single MIRROR) tall) "MultiToggle.Instances" "Toggle MIRROR" (sendMessage (Toggle MIRROR))
  , is' "NoBorders" "smartBorders" (smartBorders tall)
  , is' "NoFrillsDecoration" "bars" (noFrillsDeco shrinkText def tall)
  , is' "OnHost" "another host" (onHost "elsewhere" Full tall)
  , is' "OneBig" "stands" (OneBig (3/4) (3/4))
  , is' "PerScreen" "wider than 1280" (ifWider 1280 tall Full)
  , is' "PerWorkspace" "Full on 1" (onWorkspace "1" Full tall)
  , is' "PositionStoreFloat" "stands" positionStoreFloat
  , is' "Reflect" "reflectHoriz" (reflectHoriz tall)
  , is' "Renamed" "stands" (renamed [Replace "other"] tall)
  , is' "ResizableThreeColumns" "stands" (ResizableThreeColMid 1 0.03 0.5 [])
  , is' "ResizableTile" "stands" (ResizableTall 1 0.03 0.5 [])
  , tryIn (ResizableTall 1 0.03 0.5 []) "ResizableTile" "b higher" (named "b" focus >> sendMessage MirrorExpand)
  , is' "ResizeScreen" "resizeHorizontal 40" (resizeHorizontal 40 Full)
  , is' "Roledex" "stands" Roledex
  , is' "ShowWName" "shows the name" (showWName tall)
  , is' "SideBorderDecoration" "stands" (sideBorderLayout def tall)
  , is' "SimpleDecoration" "bars" (simpleDeco shrinkText def tall)
  , is' "SimpleFloat" "stands" simpleFloat
  , is' "Simplest" "stands" Simplest
  , is' "SimplestFloat" "stands" simplestFloat
  , is' "SortedLayout" "d before a" (sorted [Title "d", Title "a"] Grid)
  , is' "Spacing" "10 all round" (spacingWithEdge 10 tall)
  , is' "Spiral" "stands" (spiral (6/7))
  , is' "Square" "stands" Square
  , is' "StackTile" "stands" (StackTile 1 0.03 0.5)
  , is' "StateFull" "stands" StateFull
  , is' "Stoppable" "stands" (stoppable tall)
  , tryIn (subLayout [] (Simplest ||| Accordion) tall) "SubLayouts" "a and b one group" (named "a" (\a -> named "b" (sendMessage . Merge a)))
  , is' "TabBarDecoration" "stands" (simpleTabBar tall)
  , is' "Tabbed" "stands" simpleTabbed
  , is' "Tabbed" "bottom" simpleTabbedBottom
  , is' "TallMastersCombo" "stands" (tmsCombineTwoDefault (Tall 0 0.03 0.5) simpleTabbed)
  , tryIn (tmsCombineTwoDefault (Tall 0 0.03 0.5) simpleTabbed) "TallMastersCombo" "SwitchOrientation" (sendMessage SwitchOrientation)
  , is' "ThreeColumns" "stands" (ThreeColMid 1 0.03 0.5)
  , tryIn (toggleLayouts Full tall) "ToggleLayouts" "ToggleLayout" (sendMessage ToggleLayout)
  , tryIn (trackFloating Full) "TrackFloating" "b was used, a floats" (named "b" focus >> named "a" (\w -> windows (W.float w (W.RationalRect 0.2 0.2 0.3 0.3)) >> focus w))
  , is' "TwoPane" "stands" (TwoPane 0.03 0.5)
  , is' "TwoPanePersistent" "stands" (TwoPanePersistent Nothing 0.03 0.5)
  , is' "VoidBorders" "stands" (voidBorders Full)
  , tryIn (windowArrange tall) "WindowArranger" "a moved right 50" (sendMessage Arrange >> sendMessage (MoveRight 50))
  , tryIn (windowNavigation tall) "WindowNavigation" "Go R" (sendMessage (Go R))
  , tryIn (windowNavigation tall) "WindowNavigation" "Swap R" (sendMessage (XMonad.Layout.WindowNavigation.Swap R))
  , is' "WindowSwitcherDecoration" "stands" (windowSwitcherDecoration shrinkText def (draggingVisualizer tall))
  , tryIn (workspaceDir "/tmp" tall) "WorkspaceDir" "in /tmp" (io getCurrentDirectory >>= note)
  , is' "ZoomRow" "stands" zoomRow
  , tryIn zoomRow "ZoomRow" "zoomIn" (sendMessage zoomIn)
  ] def {workspaces = map show [1 .. 9 :: Int], modMask = mod4Mask, layoutHook = tall}
