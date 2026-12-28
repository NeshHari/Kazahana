-- | A prompt for the passwords in `pass`, the password store. It needs the packages pass and
-- wl-clipboard. The clipboard is emptied after 45 seconds, which pass itself does.
--
-- In xmonad.hs, with the other imports and in the list `parts`:
--
-- > import Passwords (passwordsPart)
-- > passwordsPart,
--
-- Keys: M-M1-p copies a password, M-M1-S-p a one-time code (with the package pass-otp)
module Passwords (passwordsPart) where

import Custom.MyPart
import Look (prompt)
import XMonad.Prompt.Pass

passwordsPart :: Part
passwordsPart = (part "passwords") {binds = [("M-M1-p", passPrompt prompt), ("M-M1-S-p", passOTPPrompt prompt)]}
