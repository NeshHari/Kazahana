{-# LANGUAGE LambdaCase #-}

-- | A countdown, written with a timer and a little state of its own. An example of how a part can wait
-- without stopping xmonad.
--
-- In xmonad.hs, with the other imports and in the list `parts`:
--
-- > import Countdown (countdownPart)
-- > countdownPart,
--
-- Keys: M-M1-f starts it, and again stops it
module Countdown (countdownPart) where

import Custom.MyPart
import Data.Monoid (All (..))
import XMonad
import XMonad.Util.ExtensibleState qualified as XS
import XMonad.Util.Run (safeSpawn)
import XMonad.Util.Timer (TimerId, handleTimer, startTimer)

minutes :: Rational
minutes = 25

-- | The timer that runs, if one does. It is gone after M-q.
newtype CountingDown = CountingDown (Maybe TimerId)

instance ExtensionClass CountingDown where
  initialValue = CountingDown Nothing

countdownPart :: Part
countdownPart = (part "countdown") {happens = over, binds = [("M-M1-f", toggle)]}
  where
    toggle =
      XS.get >>= \case
        CountingDown (Just _) -> XS.put (CountingDown Nothing) >> say "Stopped"
        CountingDown Nothing -> do
          timer <- startTimer (minutes * 60)
          XS.put (CountingDown (Just timer))
          say (show (round minutes :: Int) ++ " minutes from now")
    over e = do
      CountingDown running <- XS.get
      _ <- maybe (pure Nothing) (\timer -> handleTimer timer e (XS.put (CountingDown Nothing) >> say "Time is up" >> pure Nothing)) running
      pure (All True)
    say = safeSpawn "notify-send" . (["-a", "Countdown", "--"] ++) . pure
