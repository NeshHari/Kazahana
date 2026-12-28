-- | Hyper is Caps Lock held: Ctrl, Super, Alt and Shift at once (watari/src/hyper.rs).
-- Its letters are keys like all others. Held alone for a moment, the island shows them.
module Custom.MyHyper (hyperPart) where

import Custom.MyIsland (island)
import Custom.MyPart
import Data.Bits ((.&.))
import Data.Monoid (All (..))
import XMonad
import XMonad.Util.ExtensibleState qualified as XS
import XMonad.Util.Timer

data Held = Idle | Waits TimerId | Shown

instance ExtensionClass Held where
  initialValue = Idle

hyperPart :: Part
hyperPart = (part "hyper") {happens = \e -> All True <$ held e}

held :: Event -> X ()
held e = case e of
  ModifiersChanged before now
    | hyper now && not (hyper before) -> over >> startTimer 0.5 >>= XS.put . Waits
    | hyper before && not (hyper now) -> over
  KeyPressed {} -> over
  TimerFired n -> do
    now <- XS.get
    case now of
      Waits it | it == n -> XS.put Shown >> island "hyper held"
      _ -> pure ()
  _ -> pure ()
  where
    hyper mask = mask .&. four == four
    four = controlMask .|. shiftMask .|. mod1Mask .|. mod4Mask

over :: X ()
over = do
  now <- XS.get
  case now of
    Idle -> pure ()
    Waits _ -> XS.put Idle
    Shown -> XS.put Idle >> island "hyper let"
