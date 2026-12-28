{-# LANGUAGE GHC2021 #-}
-- | The actions of xmonad-contrib, and those of its utilities that do something,
-- each on four real windows.
module Main (main) where

import qualified Data.Map as M
import Data.Monoid (All (..))
import Try
import XMonad
import qualified XMonad.StackSet as W
import qualified XMonad.Actions.AfterDrag as AfterDrag
import qualified XMonad.Actions.BluetileCommands as Bluetile
import qualified XMonad.Actions.Commands as Commands
import qualified XMonad.Actions.CopyWindow as Copy
import qualified XMonad.Actions.CycleRecentWS as Recent
import qualified XMonad.Actions.CycleSelectedLayouts as Some
import qualified XMonad.Actions.CycleWS as Cycle
import qualified XMonad.Actions.CycleWindows as Windows
import qualified XMonad.Actions.DeManage as DeManage
import qualified XMonad.Actions.DwmPromote as Dwm
import qualified XMonad.Actions.DynamicProjects as Projects
import qualified XMonad.Actions.DynamicWorkspaceGroups as WSGroups
import qualified XMonad.Actions.DynamicWorkspaceOrder as Order
import qualified XMonad.Actions.DynamicWorkspaces as Dynamic
import qualified XMonad.Actions.FindEmptyWorkspace as Empty
import qualified XMonad.Actions.FloatKeys as FloatKeys
import qualified XMonad.Actions.FloatSnap as Snap
import qualified XMonad.Actions.FocusNth as Nth
import qualified XMonad.Actions.GroupNavigation as GroupNav
import qualified XMonad.Actions.LinkWorkspaces as Link
import qualified XMonad.Actions.MessageFeedback as Feedback
import qualified XMonad.Actions.Minimize as Min
import qualified XMonad.Actions.Navigation2D as Nav
import qualified XMonad.Actions.NoBorders as Borders
import qualified XMonad.Actions.OnScreen as OnScreen
import qualified XMonad.Actions.PerLayoutKeys as PerLayout
import qualified XMonad.Actions.PerWindowKeys as PerWindow
import qualified XMonad.Actions.PerWorkspaceKeys as PerWorkspace
import qualified XMonad.Actions.PhysicalScreens as Physical
import qualified XMonad.Actions.Plane as Plane
import qualified XMonad.Actions.Profiles as Profiles
import qualified XMonad.Actions.Promote as Promote
import qualified XMonad.Actions.RandomBackground as Random
import qualified XMonad.Actions.RepeatAction as Repeat
import qualified XMonad.Actions.RotSlaves as Rot
import qualified XMonad.Actions.RotateSome as RotSome
import qualified XMonad.Actions.Sift as Sift
import qualified XMonad.Actions.SimpleDate as Date
import qualified XMonad.Actions.SinkAll as Sink
import qualified XMonad.Actions.SpawnOn as SpawnOn
import qualified XMonad.Actions.SwapPromote as SwapPromote
import qualified XMonad.Actions.SwapWorkspaces as SwapWS
import qualified XMonad.Actions.TagWindows as Tag
import qualified XMonad.Actions.ToggleFullFloat as FullFloat
import qualified XMonad.Actions.TopicSpace as Topic
import qualified XMonad.Actions.UpdateFocus as UpdateFocus
import qualified XMonad.Actions.UpdatePointer as Pointer
import qualified XMonad.Actions.Warp as Warp
import qualified XMonad.Actions.WindowBringer as Bringer
import qualified XMonad.Actions.WindowGo as Go
import qualified XMonad.Actions.WithAll as WithAll
import qualified XMonad.Actions.Workscreen as Workscreen
import qualified XMonad.Actions.WorkspaceCursors as Cursors
import qualified XMonad.Actions.WorkspaceNames as Names
import qualified XMonad.Layout.LimitWindows as Limit
import qualified XMonad.Layout.Minimize as LMin
import qualified XMonad.Util.ActionCycle as ActionCycle
import qualified XMonad.Util.ActionQueue as Queue
import qualified XMonad.Util.Cursor as Cursor
import qualified XMonad.Util.DebugWindow as DebugWindow
import qualified XMonad.Util.Dmenu as Dmenu
import qualified XMonad.Util.DynamicScratchpads as DynSP
import qualified XMonad.Util.ExclusiveScratchpads as Exclusive
import qualified XMonad.Util.Font as Font
import qualified XMonad.Util.Loggers as Loggers
import qualified XMonad.Util.NamedScratchpad as NS
import qualified XMonad.Util.NamedWindows as NamedWindows
import qualified XMonad.Util.NoTaskbar as NoTaskbar
import qualified XMonad.Util.Paste as Paste
import qualified XMonad.Util.PositionStore as PositionStore
import qualified XMonad.Util.Process as Process
import qualified XMonad.Util.PureX as PureX
import qualified XMonad.Util.RemoteWindows as Remote
import qualified XMonad.Util.Run as Run
import qualified XMonad.Util.Scratchpad as Scratch
import qualified XMonad.Util.SessionStart as Session
import qualified XMonad.Util.SpawnNamedPipe as Pipe
import qualified XMonad.Util.SpawnOnce as Once
import qualified XMonad.Util.StickyWindows as Sticky
import qualified XMonad.Util.StringProp as StringProp
import qualified XMonad.Util.Timer as Timer
import qualified XMonad.Util.WindowProperties as Props
import qualified XMonad.Util.WindowState as WindowState
import qualified XMonad.Util.WorkspaceCompare as Compare
import qualified XMonad.Util.XSelection as Selection
import qualified XMonad.Hooks.WorkspaceHistory as History
import XMonad.Util.Types

go :: String -> X ()
go n = named n focus

-- | Puts b and c on workspace 2, d on 3.
spread :: X ()
spread = named "b" (windows . W.shiftWin "2") >> named "c" (windows . W.shiftWin "2") >> named "d" (windows . W.shiftWin "3")

floated :: String -> X ()
floated n = named n $ \w -> windows (W.float w (W.RationalRect 0.25 0.25 0.25 0.25))

pads :: NS.NamedScratchpads
pads = [NS.NS "a" "true" (title =? "a") (NS.customFloating (W.RationalRect 0.1 0.1 0.8 0.8)), NS.NS "b" "true" (title =? "b") NS.defaultFloating]

exclusive :: Exclusive.ExclusiveScratchpads
exclusive = Exclusive.mkXScratchpads [("a", "true", title =? "a"), ("b", "true", title =? "b")] (NS.customFloating (W.RationalRect 0.1 0.1 0.8 0.8))

topics :: Topic.TopicConfig
topics = def {Topic.topicDirs = M.fromList [("2", "/tmp")], Topic.topicActions = M.fromList [("2", note "the topic's own action")], Topic.defaultTopic = "1"}

main :: IO ()
main = xmonad (tryThem (trials ++ screens) base)

base :: XConfig Tall
base = Nav.withNavigation2DConfig def . Profiles.addProfiles def {Profiles.workspaceExcludes = [], Profiles.profiles = [Profiles.Profile "work" ["1", "2"], Profiles.Profile "home" ["3", "4"]], Profiles.startingProfile = "work"}
  . Sticky.sticky . Queue.actionQueue . Projects.dynamicProjects [Projects.Project "2" "/tmp" (Just (note "the project's start hook"))]
  $ def {workspaces = map show [1 .. 9 :: Int], modMask = mod4Mask, layoutHook = Tall 1 0.03 0.5
        , logHook = GroupNav.historyHook >> History.workspaceHistoryHook >> SwapPromote.masterHistoryHook, handleEventHook = \e -> UpdateFocus.focusOnMouseMove e >> pure (All True)
        , manageHook = SpawnOn.manageSpawn}

trials :: [Try]
trials =
  [ try "AfterDrag" "ifClick, no drag" (AfterDrag.ifClick (note "clicked"))
  , try "BluetileCommands" "their number" (Bluetile.bluetileCommands >>= note . show . length)
  , try "Commands" "run focus-down" (Commands.runCommand' "focus-down")
  , try "CopyWindow" "a also on 2, then go there" (windows (Copy.copy "2") >> windows (W.greedyView "2"))
  , try "CopyWindow" "a everywhere, then kill1" (windows Copy.copyToAll >> Copy.kill1)
  , try "CopyWindow" "killAllOtherCopies" (windows Copy.copyToAll >> Copy.killAllOtherCopies >> Copy.wsContainingCopies >>= note . show)
  , try "CycleRecentWS" "toggleRecentWS" (windows (W.view "3") >> Recent.toggleRecentWS)
  , tryIn (Tall 1 0.03 0.5 ||| Full) "CycleSelectedLayouts" "to Full" (Some.cycleThroughLayouts ["Tall", "Full"])
  , try "CycleWS" "nextWS" Cycle.nextWS
  , try "CycleWS" "moveTo Next emptyWS" (spread >> Cycle.moveTo Next Cycle.emptyWS)
  , try "CycleWS" "shiftToNext" Cycle.shiftToNext
  , try "CycleWS" "toggleWS" (windows (W.view "4") >> Cycle.toggleWS)
  , try "CycleWindows" "rotFocusedUp" Windows.rotFocusedUp
  , try "CycleWindows" "rotUnfocusedUp" Windows.rotUnfocusedUp
  , try "CycleWindows" "rotOpposite" Windows.rotOpposite
  , try "DeManage" "d" (named "d" DeManage.demanage)
  , try "DwmPromote" "b" (go "b" >> Dwm.dwmpromote)
  , try "DynamicProjects" "switch to 2" (Projects.lookupProject "2" >>= mapM_ Projects.switchProject)
  , try "DynamicWorkspaceGroups" "add and view" (WSGroups.addRawWSGroup "g" [(0, "5")] >> WSGroups.viewWSGroup "g")
  , try "DynamicWorkspaceOrder" "1 swaps with the next" (Order.swapWith Next Cycle.anyWS >> Order.getSortByOrder >>= \f -> gets (map W.tag . f . W.workspaces . windowset) >>= note . show)
  , try "DynamicWorkspaces" "add x" (Dynamic.addWorkspace "x")
  , try "DynamicWorkspaces" "rename 1, remove x" (Dynamic.renameWorkspaceByName "one" >> Dynamic.removeEmptyWorkspaceByTag "x" >> gets (map W.tag . W.workspaces . windowset) >>= note . show)
  , try "DynamicWorkspaces" "name back" (gets (W.currentTag . windowset) >> Dynamic.renameWorkspaceByName "1")
  , try "FindEmptyWorkspace" "viewEmptyWorkspace" (spread >> Empty.viewEmptyWorkspace)
  , try "FindEmptyWorkspace" "tagToEmptyWorkspace" Empty.tagToEmptyWorkspace
  , try "FloatKeys" "move by 100,50" (floated "a" >> named "a" (\w -> after (FloatKeys.keysMoveWindow (100, 50) w)))
  , try "FloatKeys" "wider by 100 on the right" (floated "a" >> named "a" (\w -> after (FloatKeys.keysResizeWindow (100, 0) (0, 0) w)))
  , try "FloatKeys" "directionMoveWindow R" (floated "a" >> named "a" (\w -> after (FloatKeys.directionMoveWindow 40 R w)))
  , try "FloatSnap" "snapMove L" (floated "a" >> named "a" (\w -> after (Snap.snapMove L Nothing w)))
  , try "FloatSnap" "snapGrow R" (floated "a" >> named "a" (\w -> after (Snap.snapGrow R Nothing w)))
  , try "FloatSnap" "snapShrink D" (floated "a" >> named "a" (\w -> after (Snap.snapShrink D Nothing w)))
  , try "FocusNth" "third" (Nth.focusNth 2)
  , try "FocusNth" "swapNth third" (Nth.swapNth 2)
  , try "GroupNavigation" "nextMatch History, after a then c" (go "c" >> after (GroupNav.nextMatch GroupNav.History (pure True)))
  , try "GroupNavigation" "nextMatch Forward" (GroupNav.nextMatch GroupNav.Forward (title =? "c"))
  , try "MessageFeedback" "sendMessageB" (Feedback.sendMessageB Shrink >>= note . show)
  , tryIn (LMin.minimize (Tall 1 0.03 0.5)) "Minimize" "a" (named "a" Min.minimizeWindow)
  , tryIn (LMin.minimize (Tall 1 0.03 0.5)) "Minimize" "a, and back" (named "a" Min.minimizeWindow >> after (Min.withLastMinimized Min.maximizeWindowAndFocus))
  , try "Navigation2D" "windowGo R" (Nav.windowGo R False)
  , try "Navigation2D" "windowSwap R" (Nav.windowSwap R False)
  , try "Navigation2D" "switchLayer" (floated "a" >> after Nav.switchLayer)
  , try "NoBorders" "toggleBorder a" (named "a" Borders.toggleBorder)
  , try "PerLayoutKeys" "Tall" (PerLayout.bindByLayout [("Tall", note "for Tall"), ("", note "other")])
  , try "PerWindowKeys" "a" (PerWindow.bindFirst [(title =? "a", note "for a"), (pure True, note "other")])
  , try "PerWorkspaceKeys" "1" (PerWorkspace.bindOn [("1", note "for 1"), ("", note "other")])
  , try "Plane" "to the right" (Plane.planeMove (Plane.Lines 3) Plane.Finite Plane.ToRight)
  , try "Profiles" "to home" (Profiles.switchToProfile "home" >> Profiles.currentProfile >>= note)
  , try "Profiles" "back to work" (Profiles.switchToProfile "work" >> Profiles.currentProfile >>= note)
  , try "Promote" "b" (go "b" >> Promote.promote)
  , try "RandomBackground" "runs a terminal" (Random.randomBg (Random.HSV 100 100))
  , try "RepeatAction" "focus down twice" (snd (Repeat.rememberActions () [((), windows W.focusDown)] !! 1) >> Repeat.repeatLast)
  , try "RotSlaves" "rotSlavesUp" Rot.rotSlavesUp
  , try "RotSlaves" "rotAllUp" Rot.rotAllUp
  , tryIn (Limit.limitWindows 2 (Tall 1 0.03 0.5)) "RotateSome" "surfaceNext" RotSome.surfaceNext
  , try "Sift" "siftDown" (windows Sift.siftDown)
  , try "SimpleDate" "runs dzen2" Date.date
  , try "SinkAll" "a and b float, sink" (floated "a" >> floated "b" >> Sink.sinkAll)
  , try "SwapPromote" "c, then swapPromote" (go "c" >> after (SwapPromote.swapPromote' False))
  , try "SwapWorkspaces" "1 with 3" (windows (SwapWS.swapWithCurrent "3"))
  , try "TagWindows" "tag c, focusUpTagged" (named "c" (Tag.addTag "x") >> Tag.focusUpTagged "x" >> named "c" (\w -> Tag.getTags w >>= note . show))
  , try "ToggleFullFloat" "a" (named "a" FullFloat.toggleFullFloat)
  , try "ToggleFullFloat" "a, and back" (named "a" FullFloat.toggleFullFloat >> named "a" (after . FullFloat.toggleFullFloat))
  , try "TopicSpace" "switchTopic 2" (Topic.switchTopic topics "2")
  , try "TopicSpace" "back to the last" (Topic.switchTopic topics "2" >> Topic.switchTopic topics "1" >> Topic.switchNthLastFocused topics 1)
  , try "UpdatePointer" "to the middle of c" (go "c" >> after (Pointer.updatePointer (0.5, 0.5) (0, 0)))
  , try "UpdateFocus" "pointer over c, focusUnderPointer" (Warp.warpToWindow 1.5 0.5 >> after UpdateFocus.focusUnderPointer)
  , try "Warp" "to a, a quarter in" (Warp.warpToWindow 0.25 0.25)
  , try "Warp" "banish" (Warp.banish Warp.LowerRight)
  , try "WindowBringer" "bringWindow b from 2" (spread >> named "b" (windows . Bringer.bringWindow))
  , try "WindowBringer" "windowMap" (Bringer.windowMap >>= note . show . M.keys)
  , try "WindowGo" "raise c" (Go.raise (title =? "c"))
  , try "WindowGo" "runOrRaise, not there" (Go.runOrRaise "true" (title =? "none"))
  , try "WindowGo" "raiseMaster c" (Go.raiseMaster (pure ()) (title =? "c"))
  , try "WithAll" "sink all" (floated "a" >> floated "c" >> WithAll.sinkAll)
  , try "Workscreen" "to the second" (Workscreen.configWorkscreen (Workscreen.fromWorkspace 1 (map show [1 .. 9 :: Int])) >> Workscreen.viewWorkscreen 1)
  , tryIn (Cursors.workspaceCursors (Cursors.makeCursors [["1", "2", "3"]]) (Tall 1 0.03 0.5)) "WorkspaceCursors" "one on" (Cursors.modifyLayer W.focusDown' 1)
  , try "WorkspaceNames" "name of 1" (Names.setCurrentWorkspaceName "mail" >> Names.getCurrentWorkspaceName >>= note . show)
  , try "ActionCycle" "three times" (mapM_ (const cyc) [1 :: Int, 2, 3])
  , try "ActionQueue" "queued" (Queue.enqueue (note "from the queue"))
  , try "Cursor" "setDefaultCursor" (Cursor.setDefaultCursor Cursor.xC_left_ptr)
  , try "DebugWindow" "a" (named "a" (\w -> DebugWindow.debugWindow w >>= note))
  , try "Dmenu" "without a dmenu" (Dmenu.dmenu ["one", "two"] >>= note . show)
  , try "DynamicScratchpads" "a away" (named "a" (DynSP.makeDynamicSP "p") >> after (DynSP.spawnDynamicSP "p"))
  , try "DynamicScratchpads" "a away and back" (named "a" (DynSP.makeDynamicSP "q") >> DynSP.spawnDynamicSP "q" >> after (DynSP.spawnDynamicSP "q"))
  , try "ExclusiveScratchpads" "a here, then b" (Exclusive.scratchpadAction exclusive "a" >> after (Exclusive.scratchpadAction exclusive "b"))
  , try "Font" "width of a word" (Font.initXMF "xft:monospace-12" >>= \f -> withDisplay' (\d -> Font.textWidthXMF d f "island") >>= note . show)
  , try "Loggers" "title, layout, load" (sequence [Loggers.logTitle, Loggers.logLayout, Loggers.logCurrent, Loggers.loadAvg, Loggers.date "%H"] >>= note . show)
  , try "NamedScratchpad" "a away" (NS.namedScratchpadAction pads "a")
  , try "NamedScratchpad" "a away and back" (NS.namedScratchpadAction pads "a" >> after (NS.namedScratchpadAction pads "a"))
  , try "NamedWindows" "getName" (named "a" (\w -> NamedWindows.getName w >>= note . show))
  , try "NoTaskbar" "a" (named "a" NoTaskbar.markNoTaskbar)
  , try "Paste" "sendKey" (Paste.sendKey noModMask xK_x)
  , try "PositionStore" "insert and ask" (named "a" (\w -> PositionStore.modifyPosStore (\s -> PositionStore.posStoreInsert s w (Rectangle 1 2 30 40) (Rectangle 0 0 1600 1000)) >> PositionStore.getPosStore >>= \s -> note (show (PositionStore.posStoreQuery s w (Rectangle 0 0 1600 1000)))))
  , try "Process" "parents of this" (io (Process.getPPIDChain 1) >>= note . show)
  , try "PureX" "focus c" (named "c" (PureX.defile . PureX.focusWindow))
  , try "RemoteWindows" "isLocal" (named "a" (\w -> Remote.isLocalWindow w >>= note . show))
  , try "Run" "runProcessWithInput" (Run.runProcessWithInput "cat" [] "hello" >>= note)
  , try "Scratchpad" "action" (Scratch.scratchpadSpawnActionCustom "true")
  , try "SessionStart" "doOnce" (Session.isSessionStart >>= note . show)
  , try "SpawnNamedPipe" "open and ask" (Pipe.spawnNamedPipe "cat >/dev/null" "p" >> Pipe.getNamedPipe "p" >>= note . maybe "none" (const "there"))
  , try "SpawnOn" "e opens on 3" (takes 1500 >> SpawnOn.spawnOn "3" "WINDOW_TITLE=e exec qs -p $WINDOW")
  , try "SpawnOnce" "twice" (Once.spawnOnce "echo once >>$HOME/once" >> Once.spawnOnce "echo once >>$HOME/once" >> takes 500 >> spawn "sleep 0.3; echo \"  note: ran $(wc -l <$HOME/once) time\" >>$TRIED")
  , try "StickyWindows" "a sticks, go to 2" (named "a" Sticky.stick >> windows (W.greedyView "2"))
  , try "StringProp" "set and ask" (withDisplay' (\d -> StringProp.setStringProp d "X" "y" >> StringProp.getStringProp d "X") >>= note . show)
  , try "Timer" "0.05 s" (Timer.startTimer 0.05 >>= note . ("started " ++) . const "")
  , try "WindowProperties" "Title a and not Title b" (named "a" (\w -> Props.hasProperty (Props.Title "a" `Props.And` Props.Not (Props.Title "b")) w >>= note . show))
  , try "WindowState" "put and get" (named "a" (\w -> WindowState.runStateQuery (WindowState.put (Just (5 :: Int))) w >> WindowState.runStateQuery WindowState.get w >>= \n -> note (show (n :: Maybe Int))))
  , try "WorkspaceCompare" "getSortByTag" (Compare.getSortByTag >>= \f -> gets (map W.tag . f . W.workspaces . windowset) >>= note . show)
  , try "XSelection" "getSelection" (Selection.getSelection >>= note . show)
  ]
  where
    cyc = ActionCycle.cycleAction "x" [note "one", note "two"]
    withDisplay' f = asks display >>= f

-- | With two screens (SECOND=1600x1000).
screens :: [Try]
screens =
  [ try "CycleWS" "screens: nextScreen" Cycle.nextScreen
  , try "CycleWS" "screens: shiftNextScreen" Cycle.shiftNextScreen
  , try "CycleWS" "screens: swapNextScreen" Cycle.swapNextScreen
  , try "LinkWorkspaces" "screens: 1 with 2, then 3 here" (Link.toggleLinkWorkspaces Link.defaultMessageConf >> Link.switchWS (windows . W.view) Link.defaultMessageConf "3" >> after (Link.switchWS (windows . W.view) Link.defaultMessageConf "1"))
  , try "OnScreen" "screens: 5 on the second" (windows (OnScreen.viewOnScreen 1 "5"))
  , try "PhysicalScreens" "screens: view the second" (Physical.viewScreen def (Physical.P 1))
  , try "PhysicalScreens" "screens: send to the second" (Physical.sendToScreen def (Physical.P 1))
  , try "Navigation2D" "screens: screenGo R" (Nav.screenGo R False)
  , try "Navigation2D" "screens: windowToScreen R" (Nav.windowToScreen R False)
  , try "Warp" "screens: to the second" (Warp.warpToScreen 1 0.5 0.5)
  , try "TagWindows" "screens: shiftToScreen" (named "a" (windows . Tag.shiftToScreen 1))
  ]
