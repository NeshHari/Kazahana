-- | The pointer goes along: if the focus moves by a key, the pointer jumps into the middle of that
-- window. Useful on several screens, and with a program that scrolls what is under the pointer.
--
-- In xmonad.hs, with the other imports and in the list `parts`:
--
-- > import Pointer (pointerPart)
-- > pointerPart,
--
-- Keys: none
module Pointer (pointerPart) where

import Control.Monad (when)
import Custom.MyPart
import XMonad
import XMonad.Actions.UpdatePointer (updatePointer)
import XMonad.StackSet qualified as W
import XMonad.Util.ExtensibleState qualified as XS

-- | The window that had the focus last. Without it the pointer would be fetched back at every
-- change, also of a title, and could not leave the window: here a click gives the focus.
newtype Followed = Followed (Maybe Window)

instance ExtensionClass Followed where
  initialValue = Followed Nothing

-- | The first pair is the place in the window, from its upper left corner; (0.5, 0.5) is the middle. The
-- second lets it stop short of there: with (1, 1) it only goes to the edge. If the pointer is in the window
-- already, it stays where it is.
pointerPart :: Part
pointerPart = (part "pointer goes along") {changed = follow}
  where
    follow = do
      now <- gets (W.peek . windowset)
      Followed before <- XS.get
      when (now /= before) $ do
        XS.put (Followed now)
        updatePointer (0.5, 0.5) (0, 0)
