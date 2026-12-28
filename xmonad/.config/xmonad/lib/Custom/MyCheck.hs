-- | Mistakes the compiler cannot see: a key xmonad cannot read, or a key, a
-- message or the name of a part used twice. xmonad would drop such a key without
-- a word. `build` runs this before a new config replaces the old one.
module Custom.MyCheck (checkConfig, checkKeys) where

import Custom.MyPart
import Data.List (group, sort)
import XMonad
import XMonad.Util.EZConfig (readKeySequence)

-- | The mistakes, in plain words.
checkConfig :: KeyMask -> [(String, X ())] -> [Part] -> [String]
checkConfig modifier bound parts =
  checkKeys modifier (map fst (bound ++ concatMap binds parts))
    ++ ["two parts are called " ++ n | n <- twice (map name parts)]
    ++ ["two parts listen to " ++ n | n <- twice (heard parts)]

checkKeys :: KeyMask -> [String] -> [String]
checkKeys modifier keys' =
  ["xmonad cannot read the key " ++ k | (k, Nothing) <- known]
    -- M-S-a and S-M-a are the same key, so compare them parsed.
    ++ ["the key " ++ k ++ " is there twice" | (k, Just s) <- known, length [() | (_, Just s') <- known, s == s'] > 1]
  where
    known = [(k, readKeySequence def {modMask = modifier} k) | k <- keys']

twice :: [String] -> [String]
twice names = [n | n : _ : _ <- group (sort names)]
