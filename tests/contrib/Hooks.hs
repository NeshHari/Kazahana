{-# LANGUAGE GHC2021 #-}
-- | The hooks of xmonad-contrib, with windows that open, ask for attention and
-- change their name, and with what a bar or a script would do.
module Main (main) where

import qualified Data.Map as M
import Data.Monoid (All (..))
import Try
import XMonad
import qualified XMonad.StackSet as W
import qualified XMonad.Hooks.BorderPerWindow as BorderPerWindow
import qualified XMonad.Hooks.CurrentWorkspaceOnTop as OnTop
import qualified XMonad.Hooks.DebugEvents as DebugEvents
import qualified XMonad.Hooks.DebugKeyEvents as DebugKeys
import qualified XMonad.Hooks.DebugStack as DebugStack
import qualified XMonad.Hooks.DynamicBars as DynamicBars
import qualified XMonad.Hooks.DynamicHooks as DynamicHooks
import qualified XMonad.Hooks.DynamicIcons as Icons
import qualified XMonad.Hooks.EwmhDesktops as Ewmh
import qualified XMonad.Hooks.FadeInactive as Fade
import qualified XMonad.Hooks.FadeWindows as FadeW
import qualified XMonad.Hooks.FloatConfigureReq as FloatReq
import qualified XMonad.Hooks.FloatNext as FloatNext
import qualified XMonad.Hooks.Focus as Focus
import qualified XMonad.Hooks.InsertPosition as Insert
import qualified XMonad.Hooks.ManageDebug as ManageDebug
import qualified XMonad.Hooks.ManageDocks as Docks
import qualified XMonad.Hooks.ManageHelpers as Helpers
import qualified XMonad.Hooks.Minimize as Minimize
import qualified XMonad.Hooks.Modal as Modal
import qualified XMonad.Hooks.OnPropertyChange as OnChange
import qualified XMonad.Hooks.Place as Place
import qualified XMonad.Hooks.PositionStoreHooks as PositionStore
import qualified XMonad.Hooks.Qubes as Qubes
import qualified XMonad.Hooks.RefocusLast as Refocus
import qualified XMonad.Hooks.Rescreen as Rescreen
import qualified XMonad.Hooks.ScreenCorners as Corners
import qualified XMonad.Hooks.Script as Script
import qualified XMonad.Hooks.ServerMode as Server
import qualified XMonad.Hooks.SetWMName as WMName
import qualified XMonad.Hooks.ShowWName as ShowW
import qualified XMonad.Hooks.StatusBar as SB
import qualified XMonad.Hooks.StatusBar.PP as PP
import qualified XMonad.Hooks.StatusBar.WorkspaceScreen as WSScreen
import qualified XMonad.Hooks.TaffybarPagerHints as Taffy
import qualified XMonad.Hooks.ToggleHook as Toggle
import qualified XMonad.Hooks.UrgencyHook as Urgency
import qualified XMonad.Hooks.WallpaperSetter as Wallpaper
import qualified XMonad.Hooks.WindowSwallowing as Swallow
import qualified XMonad.Hooks.WorkspaceByPos as ByPos
import qualified XMonad.Hooks.WorkspaceHistory as History
import qualified XMonad.Hooks.XPropManage as XProp
import qualified XMonad.Layout.Fullscreen as Full
import qualified XMonad.Layout.Minimize as LMin
import qualified XMonad.Layout.PositionStoreFloat as PosFloat
import qualified XMonad.Layout.Tabbed as Tabbed
import qualified XMonad.Actions.Warp as Warp
import XMonad.River (outputNames)
import XMonad.Util.EZConfig (additionalKeysP)

-- | Opens another window, called e.
new :: X ()
new = takes 1100 >> spawn "WINDOW_COLOUR='#cba6f7' WINDOW_TITLE=e qs -p $WINDOW"

-- | The same, with this rule applied to it.
newWith :: ManageHook -> X ()
newWith h = DynamicHooks.oneShotHook (title =? "e") h >> new

send :: String -> X ()
send s = takes 600 >> spawn ("$SELF --send " ++ s)

main :: IO ()
main = do
  bar <- SB.statusBarPipe "cat >$BAR" (pure PP.def {PP.ppTitle = PP.shorten 20})
  xmonad (tryThem trials (conf bar))
  where
    conf bar = Rescreen.rescreenHook def {Rescreen.afterRescreenHook = outputNames >>= note . ("after rescreen: " ++) . show . map fst}
      . Modal.modal [Modal.mode "resize" (\_ -> M.fromList [((0, xK_l), note "l in the mode")])]
      . BorderPerWindow.actionQueue
      . Urgency.withUrgencyHook Urgency.NoUrgencyHook
      . SB.withSB bar
      $ def
        { workspaces = map show [1 .. 9 :: Int], modMask = mod4Mask, layoutHook = Refocus.refocusLastLayoutHook (Corners.screenCornerLayoutHook (Tall 1 0.03 0.5))
        , manageHook = composeAll [DynamicHooks.dynamicMasterHook, FloatNext.floatNextHook, Toggle.toggleHook "t" doFloat]
        , logHook = Refocus.refocusLastLogHook >> History.workspaceHistoryHook
        , startupHook = Corners.addScreenCorner Corners.SCLowerRight (note "the lower right corner")
        , handleEventHook = mconcat
            [ Refocus.refocusLastWhen Refocus.isFloat, Corners.screenCornerEventHook, Server.serverModeEventHook' (pure [("hello", note "by --send")])
            , OnChange.onTitleChange (title =? "later" --> doShift "3"), Swallow.swallowEventHook (title =? "a") (title =? "e")
            , Minimize.minimizeEventHook, FloatReq.fixSteamFlicker, Full.fullscreenEventHook ]
        } `additionalKeysP` [("M-u", note "M-u")]

trials :: [Try]
trials =
  [ try "InsertPosition" "Below Newer" (newWith (Insert.insertPosition Insert.Below Insert.Newer))
  , try "InsertPosition" "End Older" (newWith (Insert.insertPosition Insert.End Insert.Older))
  , try "ManageHelpers" "doCenterFloat" (newWith Helpers.doCenterFloat)
  , try "ManageHelpers" "doFullFloat" (newWith Helpers.doFullFloat)
  , try "ManageHelpers" "doRectFloat" (newWith (Helpers.doRectFloat (W.RationalRect 0.1 0.1 0.5 0.5)))
  , try "ManageHelpers" "doSideFloat SE" (newWith (Helpers.doSideFloat Helpers.SE))
  , try "ManageHelpers" "pid, isDialog" (named "a" (\w -> runQuery ((,) <$> Helpers.pid <*> Helpers.isDialog) w >>= \(p, d) -> note (show (fmap (> 1) p, d))))
  , try "DynamicHooks" "one shot to 2" (newWith (doShift "2"))
  , try "FloatNext" "the next floats" (FloatNext.floatNext True >> new)
  , try "ToggleHook" "the next floats" (Toggle.hookNext "t" True >> new)
  , try "Place" "smart" (newWith (Place.placeHook (Place.smart (1, 0)) <> doFloat))
  , try "Place" "placeFocused in the middle" (named "a" (\w -> windows (W.float w (W.RationalRect 0 0 0.3 0.3))) >> after (Place.placeFocused (Place.fixed (0.5, 0.5))))
  , try "BorderPerWindow" "10 wide" (newWith (BorderPerWindow.defineBorderWidth 10))
  , try "WorkspaceByPos" "the hook" (newWith ByPos.workspaceByPos)
  , try "Focus" "keepFocus" (newWith (Focus.manageFocus (Focus.new (pure True) --> Focus.keepFocus)))
  , try "ManageDebug" "names the new one" (newWith ManageDebug.manageDebug)
  , try "XPropManage" "to 4 by its title" (newWith (XProp.xPropManageHook [([(XProp.wM_NAME, any (== "e"))], XProp.pmP (W.shift "4"))]))
  , try "Qubes" "log hook" Qubes.qubesLogHook
  , try "WindowSwallowing" "e takes the place of a, whose child it is not" new
  , try "OnPropertyChange" "later goes to 3" (takes 2200 >> spawn "WINDOW_TITLE=e WINDOW_LATER=later qs -p $WINDOW")
  , try "UrgencyHook" "b asks, focusUrgent" (takes 300 >> named "b" (windows . W.shiftWin "2") >> after (named "b" Urgency.askUrgent >> after (Urgency.readUrgents >>= note . ("urgent: " ++) . show . length) >> after (after Urgency.focusUrgent)))
  , try "RefocusLast" "b, then d, toggleFocus" (named "b" focus >> after (named "d" focus) >> after (after Refocus.toggleFocus))
  , try "RefocusLast" "swapWithLast" (named "b" focus >> after (named "d" focus) >> after (after Refocus.swapWithLast))
  , try "WorkspaceHistory" "2, 3, 1" (windows (W.view "2") >> after (windows (W.view "3") >> after (windows (W.view "1") >> after (History.workspaceHistory >>= note . show))))
  , try "CurrentWorkspaceOnTop" "log hook" OnTop.currentWorkspaceOnTop
  , try "FadeInactive" "0.5" (Fade.fadeInactiveLogHook 0.5)
  , try "FadeWindows" "b half" (FadeW.fadeWindowsLogHook (composeAll [FadeW.opaque, title =? "b" --> FadeW.transparency 0.5]))
  , try "FadeWindows" "all back" (FadeW.fadeWindowsLogHook FadeW.opaque)
  , try "DynamicLog" "the line" (PP.dynamicLogString PP.def >>= note)
  , try "StatusBar.PP" "xmobar's colours" (PP.dynamicLogString PP.xmobarPP >>= note)
  , try "StatusBar.WorkspaceScreen" "combined" (WSScreen.combineWithScreenNumber (\w s -> w ++ s) PP.def >>= PP.dynamicLogString >>= note)
  , try "DynamicIcons" "icons" (Icons.dynamicIconsPP def {Icons.iconConfigIcons = title =? "a" --> Icons.appIcon "A"} PP.def >>= PP.dynamicLogString >>= note)
  , try "StatusBar" "what the pipe got" (spawn "echo \"  note: bar: $(tail -1 $BAR)\" >>$TRIED")
  , try "DynamicBars" "multiPP" (DynamicBars.multiPP PP.def PP.def)
  , try "Modal" "resize, l" (Modal.setMode "resize" >> typed "modal" "-k l" >> after (Modal.logMode >>= note . show))
  , try "Modal" "out of it, M-u" (Modal.exitMode >> typed "modal-out" "-M logo -k u")
  , try "ServerMode" "--send" (send "XMONAD_COMMAND 1")
  , try "ScreenCorners" "pointer in the corner" (takes 700 >> spawn "(echo m 1599 999 1600 1000; sleep 0.2; echo m 800 500 1600 1000; sleep 0.1) | vinput")
  , try "Script" "a hook of that name" (Script.execScriptHook "startup")
  , try "ShowWName" "flashName" (ShowW.flashName def >> typed "showwname" "''")
  , try "SetWMName" "name" (WMName.setWMName "LG3D" >> WMName.getWMName >>= note)
  , try "Rescreen" "another size" (takes 700 >> spawn "wlr-randr --output HEADLESS-1 --custom-mode 1400x900")
  , try "Rescreen" "and back" (takes 700 >> spawn "wlr-randr --output HEADLESS-1 --custom-mode 1600x1000")
  , try "DebugStack" "in words" (DebugStack.debugStackString >>= note . take 60)
  , try "DebugEvents" "the hook" (DebugEvents.debugEventsHook (ClientCommand "x") >>= note . show . getAll)
  , try "DebugKeyEvents" "the hook" (DebugKeys.debugKeyEvents (ClientCommand "x") >>= note . show . getAll)
  , try "EwmhDesktops" "log hook" Ewmh.ewmhDesktopsLogHook
  , try "TaffybarPagerHints" "log hook" Taffy.pagerHintsLogHook
  , try "WallpaperSetter" "without pictures" (Wallpaper.wallpaperSetter Wallpaper.defWallpaperConf)
  , tryIn (Docks.avoidStruts (Tall 1 0.03 0.5)) "ManageDocks" "no bar here" (Docks.onAllDocks (const (note "a bar")))
  , tryIn (LMin.minimize (Tall 1 0.03 0.5)) "Minimize" "the program asks" (takes 1800 >> spawn "WINDOW_TITLE=e WINDOW_ASKS=minimized qs -p $WINDOW")
  , tryIn (Full.fullscreenFull (Tall 1 0.03 0.5)) "Fullscreen" "the program asks, fullscreenEventHook" (takes 1800 >> spawn "WINDOW_TITLE=e WINDOW_ASKS=fullscreen qs -p $WINDOW")
  , tryIn (PosFloat.positionStoreFloat) "PositionStoreHooks" "new window" (newWith (PositionStore.positionStoreManageHook Nothing))
  , tryIn (Tabbed.simpleTabbed) "Tabbed" "click on the third tab" (Warp.warpToScreen 0 0.625 0.005 >> takes 900 >> spawn "sleep 0.3; (echo b 272 1; sleep 0.05; echo b 272 0; sleep 0.1) | vinput")
  ]
