{-# LANGUAGE GHC2021 #-}
-- | xmonad-extras, as every install has it.  tests/contrib/run gives it a sound server
-- with one made-up speaker, and a made-up screen whose brightness is a file.
module Main (main) where

import Try
import XMonad
import qualified XMonad.Actions.Invert as Invert
import qualified XMonad.Actions.TagWindows as Tags
import qualified XMonad.Actions.Volume as Volume
import qualified XMonad.Hooks.PerWindowKbdLayout as Kbd
import qualified XMonad.Layout.LayoutBuilder as Builder
import qualified XMonad.StackSet as W
import qualified XMonad.Util.Brightness as Bright
import qualified XMonad.Util.WindowProperties as Props
import XMonad.Util.WindowPropertiesRE

main :: IO ()
main = xmonad (tryThem trials def {workspaces = map show [1 .. 9 :: Int], handleEventHook = Kbd.perWindowKbdLayout
  , manageHook = title ~? "^e+$" --> doShift "3"})

brightness, speaker :: X ()
brightness = io (readFile "/sys/class/backlight/screen/brightness") >>= note . ("the file says " ++) . takeWhile (/= '\n')
speaker = takes 300 >> spawn "echo \"  note: wpctl says $(wpctl get-volume @DEFAULT_AUDIO_SINK@)\" >>$TRIED"

said :: Show a => X a -> X ()
said act = act >>= note . show

trials :: [Try]
trials =
  [ try "WindowPropertiesRE" "~? in a manage hook: e goes to 3" (takes 1100 >> spawn "WINDOW_COLOUR='#cba6f7' WINDOW_TITLE=e qs -p $WINDOW")
  , try "WindowPropertiesRE" "hasPropertyRE" (mapM_ (\n -> named n (\w -> hasPropertyRE (RE (Props.Title "^[ab]$")) w >>= note . ((n ++ " ") ++) . show)) (words "a b c d"))
  , try "WindowPropertiesRE" "a tag" (named "c" (\w -> Tags.addTag "mail2" w >> hasPropertyRE (RE (Props.Tagged "^mail[0-9]$")) w >>= note . show))
  , tryIn (Builder.layoutP (RE (Props.Title "^[ab]$")) (Builder.relBox 0 0 0.5 1) Nothing Full $ Builder.layoutAll (Builder.relBox 0.5 0 1 1) (Tall 1 0.03 0.5)) "WindowPropertiesRE" "a and b in one box of LayoutBuilder" (windows W.focusDown)
  , try "Volume" "setVolume 40" (Volume.setVolume 40 >> said Volume.getVolume >> speaker)
  , try "Volume" "raiseVolume 5" (said (Volume.raiseVolume 5) >> speaker)
  , try "Volume" "lowerVolume 20" (said (Volume.lowerVolume 20) >> speaker)
  , try "Volume" "not over 100" (Volume.raiseVolume 200 >> speaker)
  , try "Volume" "toggleMute" (said Volume.toggleMute >> speaker)
  , try "Volume" "toggleMute again" (said Volume.toggleMute >> said Volume.getVolumeMute >> speaker)
  , try "Volume" "setVolumeMuteChannels" (Volume.setVolumeMuteChannels ["PCM"] 30 True >> said Volume.getVolumeMute >> speaker)
  , try "Brightness" "setBrightness 300" (Bright.setBrightness 300 >> brightness)
  , try "Brightness" "increase" (Bright.increase >> brightness)
  , try "Brightness" "decrease" (Bright.decrease >> brightness)
  , try "Brightness" "not over the most" (Bright.setBrightness 5000 >> brightness)
  , try "Invert" "says that it does nothing" (withDisplay (\d -> named "a" (\w -> Invert.invert d w True >> said (Invert.inversionStatus d w))))
  , try "PerWindowKbdLayout" "in the event hook" (named "b" focus)
  ]
