module Custom.MyStartupApps where

import XMonad
import XMonad.Util.SpawnOnce

myWallpaper :: String
myWallpaper = "~/wallpapers/dusk.png"

-- How much darker the wallpaper gets while windows are open, in percent.
myWallpaperDim :: Int
myWallpaperDim = 30

-- spawn runs again when xmonad restarts, spawnOnce does not.
myStartupHook :: X ()
myStartupHook = do
  spawn $ unwords ["~/scripts/wallpaper.sh", myWallpaper, show myWallpaperDim]
  spawn "killall picom; sleep 2; picom -b"
  spawnOnce "easyeffects --gapplication-service"
  spawn "~/.config/eww/scripts/startup.sh"
