-- | A mode, as in Vim: after one key the letters move and resize the window without a modifier,
-- until Escape. The word on the screen says that it has begun. M-C-m of the config is such a mode too;
-- this one is short enough to copy for a mode of your own.
--
-- In xmonad.hs, with the other imports and in the list `parts`:
--
-- > import Nudge (nudgePart)
-- > nudgePart,
--
-- Keys: M-M1-d begins it. Then h, j, k, l move, with Shift they resize, c centres, Escape ends it
module Nudge (nudgePart) where

import Custom.MyPart
import Look (words')
import XMonad
import XMonad.Actions.FloatKeys
import XMonad.Actions.ShowText (flashText, handleTimerEvent)
import XMonad.Hooks.Modal
import XMonad.StackSet qualified as W

-- | How far one press goes, in pixels.
step :: Int
step = 40

-- | A tile that is moved becomes a floating window.
nudge :: Mode
nudge =
  mode "nudge" . mkKeysEz $
    concat
      [ [(key, withFocused (keysMoveWindow (x * step, y * step))), ("S-" ++ key, withFocused (keysResizeWindow (x * step, y * step) (0, 0)))]
      | (key, x, y) <- [("h", -1, 0), ("j", 0, 1), ("k", 0, -1), ("l", 1, 0)]
      ]
      ++ [("c", withFocused centre)]
  where
    centre w = do
      Rectangle x y wide high <- gets (screenRect . W.screenDetail . W.current . windowset)
      keysMoveWindowTo (x + fromIntegral (wide `div` 2), y + fromIntegral (high `div` 2)) (1 / 2, 1 / 2) w

nudgePart :: Part
nudgePart =
  (part "nudge")
    { modes = [nudge],
      happens = handleTimerEvent,
      binds = [("M-M1-d", setMode "nudge" >> flashText words' 1 "Move: h j k l")]
    }
