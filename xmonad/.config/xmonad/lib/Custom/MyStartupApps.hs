-- | At the start: key repeat, the pointer, and EasyEffects for the sound.
module Custom.MyStartupApps (startPart) where

import Custom.MyPart
import Data.Maybe (fromMaybe, listToMaybe)
import System.Directory (XdgDirectory (XdgState), getXdgDirectory)
import System.Environment (lookupEnv)
import System.FilePath ((</>))
import System.IO.Error (catchIOError)
import Text.Read (readMaybe)
import XMonad
import XMonad.River (setCursorTheme, setKeyRepeat)
import XMonad.Util.SpawnOnce

startPart :: Part
startPart = (part "start") {starts = begin, hears = [("_ISLAND_POINTER", const wearPointer)]}

begin :: X ()
begin = do
  -- how long a key is held before it repeats (ms), and how often (per second)
  setKeyRepeat 350 35
  wearPointer
  -- Yours go here too. With spawnOnce, M-q does not start them again.
  spawnOnce "easyeffects --gapplication-service"

-- | The pointer in the theme's colours, which Watari draws, or your own, at the size Watari
-- started this desktop with. Watari sends _ISLAND_POINTER when you choose another; for a new
-- theme it restarts xmonad, which comes through here again.
wearPointer :: X ()
wearPointer = do
  pointer <- io themePointer
  size <- io (lookupEnv "XCURSOR_SIZE")
  setCursorTheme pointer (fromMaybe 24 (readMaybe =<< size))

themePointer :: IO String
themePointer = do
  file <- (</> "xw/pointer") <$> getXdgDirectory XdgState ""
  said <- (Just <$> readFile file) `catchIOError` const (pure Nothing)
  pure (fromMaybe "xw-pointer" (listToMaybe . lines =<< said))
