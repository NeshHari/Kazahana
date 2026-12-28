-- | The actions behind the keys, most of them re-exported from other modules. The
-- keys themselves are in MyKeyList, which keys/build writes from keys/keys.toml.
module Custom.MyKeys
  ( module Custom.MyCommands,
    module Custom.MyEverywhere,
    module Custom.MyPlaces,
    module Custom.MyPrograms,
    module Custom.MySearch,
    module Custom.MyWindows,
    nextLayout,
    resetLayout,
    Direction2D (..),
  )
where

import Custom.MyCommands (commandMenu, windowMenu)
import Custom.MyEverywhere (everywhere)
import Custom.MyFocus (DeepFocus (..))
import Custom.MyLayouts (MAXIMISE (..))
import Custom.MyPlaces (centre, movingMode, snap)
import Custom.MyPrograms (goGroup, goTo)
import Custom.MySearch (manual, searchGroup)
import Custom.MyWindows
import XMonad
import XMonad.Layout.MultiToggle
import XMonad.Layout.MultiToggle.Instances
import XMonad.StackSet qualified as W
import XMonad.Util.Types (Direction2D (..))

-- | M-Space. Leaves a maximised or fullscreen layout first, with one refresh for
-- both, so that the windows move only once, straight to the next layout.
nextLayout :: X ()
nextLayout = do
  untoggle
  sendMessage NextLayout

-- | M-S-Space: the first layout, with its original sizes.
resetLayout :: X ()
resetLayout = asks (layoutHook . config) >>= setLayout

-- No refresh here: the message that follows does it.
untoggle :: X ()
untoggle = do
  ws <- gets (W.workspace . W.current . windowset)
  case words (description (W.layout ws)) of
    ("Max" : _) -> sendMessageWithNoRefresh (Toggle MAXIMISE) ws
    ("Full" : _) -> sendMessageWithNoRefresh (Toggle NBFULL) ws
    ("Focus" : _) -> sendMessageWithNoRefresh DeepOut ws
    _ -> pure ()
