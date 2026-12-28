{-# LANGUAGE GHC2021 #-}
-- | The rest: dragging with a real pointer, the ready-made configs, and the
-- small tools that work on their own.
module Main (main) where

import qualified Data.Map as M
import Data.Monoid (All (..))
import Data.Semigroup (Sum (..))
import Try
import XMonad
import qualified XMonad.StackSet as W
import qualified XMonad.Actions.ConstrainedResize as Constrained
import qualified XMonad.Actions.FlexibleManipulate as Flexible
import qualified XMonad.Actions.FlexibleResize as Resize
import qualified XMonad.Actions.MouseGestures as Gestures
import qualified XMonad.Actions.TiledWindowDragging as Dragging
import qualified XMonad.Config.Arossato as Arossato
import qualified XMonad.Config.Azerty as Azerty
import qualified XMonad.Config.Bepo as Bepo
import qualified XMonad.Config.Bluetile as Bluetile
import qualified XMonad.Config.Desktop as Desktop
import qualified XMonad.Config.Gnome as Gnome
import qualified XMonad.Config.Kde as Kde
import qualified XMonad.Config.LXQt as LXQt
import qualified XMonad.Config.Mate as Mate
import qualified XMonad.Config.Sjanssen as Sjanssen
import qualified XMonad.Config.Xfce as Xfce
import qualified XMonad.Hooks.StatusBar.PP as PP
import qualified XMonad.Layout.Circle as Circle
import qualified XMonad.Layout.DraggingVisualizer as Visualizer
import qualified XMonad.Layout.Groups as Groups
import XMonad.Layout.LayoutModifier (ModifiedLayout (..))
import qualified XMonad.Layout.Monitor as Monitor
import qualified XMonad.Layout.SimpleFloat as SimpleFloat
import qualified XMonad.Util.ClickableWorkspaces as Clickable
import qualified XMonad.Util.CustomKeys as Custom
import qualified XMonad.Util.Dzen as Dzen
import qualified XMonad.Util.ExtensibleConf as XC
import qualified XMonad.Util.Hacks as Hacks
import qualified XMonad.Util.Loggers.NamedScratchpad as Loggers
import qualified XMonad.Util.NamedScratchpad as Pads
import qualified XMonad.Util.Rectangle as R
import qualified XMonad.Util.Replace as Replace
import qualified XMonad.Util.Themes as Themes
import qualified XMonad.Util.Ungrab as Ungrab

pads :: [Pads.NamedScratchpad]
pads = [Pads.NS "pad" "WINDOW_TITLE=pad qs -p $WINDOW" (title =? "pad") Pads.defaultFloating]

main :: IO ()
main = Replace.replace >> run

run :: IO ()
run = xmonad . tryThem trials . Hacks.javaHack . XC.once id (Sum (3 :: Int)) $ def
  { workspaces = map show [1 .. 9 :: Int], modMask = mod4Mask, terminal = "true"
  , layoutHook = Visualizer.draggingVisualizer (Tall 1 0.03 0.5)
  , startupHook = Loggers.nspTrackStartup pads
  , handleEventHook = Loggers.nspTrackHook pads <> Hacks.trayerPaddingXmobarEventHook <> Hacks.windowedFullscreenFixEventHook <> Hacks.fixSteamFlicker
  , keys = Custom.customKeys (const [(mod4Mask, xK_space)]) (const [((mod4Mask, xK_z), note "a key of its own")])
  , mouseBindings = \_ -> M.fromList
      [ ((mod4Mask, button1), \w -> focus w >> Flexible.mouseWindow Flexible.linear w)
      , ((mod4Mask, button3), \w -> focus w >> Resize.mouseResizeWindow w)
      , ((mod4Mask .|. shiftMask, button1), Dragging.dragWindow)
      , ((mod4Mask .|. shiftMask, button3), \w -> focus w >> Constrained.mouseResizeWindow w True)
      , ((mod4Mask .|. controlMask, button1), Gestures.mouseGesture (M.fromList [([Gestures.R, Gestures.D], const (note "right, down")), ([], const (note "no way"))]))
      , ((mod4Mask .|. controlMask, button3), \w -> focus w >> mouseMoveWindow w)
      ]
  }

-- | Drags the pointer along a path with a button and keys (Linux key codes) held.
drag :: [Int] -> Int -> [(Int, Int)] -> X ()
drag held button way = takes (80 * (2 + 2 * length held + length way) + 150) >> (spawn $ "(" ++ concat
  ([say ("m " ++ at p) | p <- take 1 way] ++ [say ("d " ++ show k) | k <- held] ++ [say ("b " ++ show button ++ " 1")]
    ++ [say ("m " ++ at p) | p <- drop 1 way] ++ [say ("b " ++ show button ++ " 0")] ++ [say ("u " ++ show k) | k <- held]) ++ ") | vinput")
  where
    say s = "echo '" ++ s ++ "'; sleep 0.08; "
    at (a, b) = unwords (map show [a, b, 1600, 1000])

super, shift', control, left, right :: Int
super = 125; shift' = 42; control = 29; left = 272; right = 273

-- | Floats b at 400,300, 400 wide and 300 high.
floats :: X ()
floats = named "b" $ \w -> windows (W.focusWindow w . W.float w (W.RationalRect 0.25 0.3 0.25 0.3))

-- | A ready-made config: its layout stands, its hooks run, its keys are there.
config' :: (LayoutClass l Window, Read (l Window)) => String -> XConfig l -> Try
config' name c = tryIn (layoutHook c) ("Config." ++ name) "layout, start and log hook, keys" $ do
  startupHook c
  logHook c
  All more <- handleEventHook c (ClientCommand "x")
  note (name ++ ": " ++ show (M.size (keys c c {layoutHook = Layout (layoutHook c)})) ++ " keys, " ++ show (length (workspaces c)) ++ " workspaces, " ++ show more)

trials :: [Try]
trials =
  [ try "FlexibleManipulate" "drag in a corner of b" (floats >> drag [super] left [(760, 560), (800, 600), (860, 660)])
  , try "FlexibleManipulate" "drag in the middle of b" (floats >> drag [super] left [(600, 450), (640, 490), (700, 550)])
  , try "FlexibleResize" "drag the upper left corner of b" (floats >> drag [super] right [(420, 320), (380, 280), (320, 220)])
  , try "ConstrainedResize" "b gets square" (floats >> drag [super, shift'] right [(600, 450), (700, 700), (900, 720)])
  , try "Operations" "mouseMoveWindow" (floats >> drag [super, control] right [(600, 450), (640, 490), (700, 550)])
  , tryIn (Visualizer.draggingVisualizer (Tall 1 0.03 0.5)) "TiledWindowDragging" "a onto c" (drag [super, shift'] left [(400, 500), (700, 500), (1200, 500)])
  , try "MouseGestures" "right, down" (drag [super, control] left [(300, 300), (500, 300), (700, 300), (700, 500), (700, 700)])
  , try "MouseGestures" "a click" (drag [super, control] left [(300, 300), (300, 300)])
  , tryIn SimpleFloat.simpleFloat "MouseResize" "the lower right corner of b" (named "b" focus >> drag [] left [(1595, 348), (1500, 300), (1400, 260)])
  , tryIn (Circle.Circle) "Circle" "old name of CircleEx" (pure ())
  , tryIn (Groups.group (Tall 1 0.03 0.5) Full) "Groups" "a group of its own" (sendMessage (Groups.Modify Groups.moveToNewGroupUp))
  , tryIn (ModifiedLayout Monitor.monitor {Monitor.prop = Monitor.Title "d", Monitor.rect = Rectangle 1200 0 400 200, Monitor.name = "m"} (Tall 1 0.03 0.5)) "Monitor" "d stays in its corner" (pure ())
  , try "ClickableWorkspaces" "in a line for a bar" (Clickable.clickablePP def >>= PP.dynamicLogString >>= note)
  , try "CustomKeys" "M-z" (typed "custom" "-M logo -k z -m logo")
  , try "Dzen" "dzenConfig" (Dzen.dzenConfig (Dzen.timeout 1) "hello")
  , try "ExtensibleConf" "what was put into the config" (XC.ask >>= \v -> note ("in the config: " ++ show (getSum <$> (v :: Maybe (Sum Int)))))
  , try "Loggers.NamedScratchpad" "one open" (Pads.namedScratchpadAction pads "pad" >> spawn "sleep 1; true" >> after (Loggers.nspActive' pads id id >>= note . show))
  , try "Hacks" "all four hooks are in this config" (pure ())
  , try "Rectangle" "half of one" (note (show (R.center (Rectangle 0 0 100 50))))
  , try "Replace" "no other there: it goes on, else this would not run" (pure ())
  , try "Ungrab" "then a program" (Ungrab.unGrab >> note "went on")
  , try "Themes" "all of them" (note (show (length Themes.listOfThemes) ++ " themes"))
  , config' "Desktop" Desktop.desktopConfig
  , config' "Gnome" Gnome.gnomeConfig
  , config' "Kde" Kde.kdeConfig
  , config' "Kde plasma" Kde.kde4Config
  , config' "LXQt" LXQt.lxqtConfig
  , config' "Mate" Mate.mateConfig
  , config' "Xfce" Xfce.xfceConfig
  , config' "Azerty" Azerty.azertyConfig
  , config' "Bepo" Bepo.bepoConfig
  , config' "Bluetile" Bluetile.bluetileConfig
  , try "Config.Arossato" "its keys" (io Arossato.arossatoConfig >>= \c -> note ("Arossato: " ++ show (length (workspaces c)) ++ " workspaces"))
  , try "Config.Sjanssen" "its keys" (note ("Sjanssen: " ++ show (length (workspaces Sjanssen.sjanssenConfig)) ++ " workspaces"))
  ]
