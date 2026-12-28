-- | Keys that open a group of keys. If you wait a moment after the first one,
-- the island shows what can follow. Its modifiers may still be held: M-C-s t and
-- M-C-s M-C-t are the same.
module Custom.MyChords (Chord (..), After (..), chords) where

import Control.Monad (void, when)
import Custom.MyDesk (Json (..))
import Custom.MyIsland (tell)
import Data.Function (on)
import Data.List (groupBy)
import Data.List.NonEmpty (NonEmpty (..))
import Data.Map.Strict qualified as M
import Data.Time.Clock.POSIX (getPOSIXTime)
import XMonad
import XMonad.River (KeyRead (..), readKey)
import XMonad.Util.EZConfig (readKeySequence)

-- | The key as in keys.toml ("t", "S-h", "<Space>"), its description, and its
-- action.
data Chord = Chord String String (X ())

-- | End after one key, or stay until Escape or Return.
data After = Once | Stay deriving (Eq)

chords :: String -> After -> [Chord] -> X ()
chords title' after cs = do
  conf <- asks config
  let keys' = M.fromList (concat [[((m .|. held, k), act) | held <- [0, mod4Mask, mod4Mask .|. controlMask]] | Chord key _ act <- cs, Just ((m, k) :| []) <- [readKeySequence conf key]])
      ends = [(held, k) | held <- [0, mod4Mask, mod4Mask .|. controlMask], k <- [xK_Escape, xK_Return]]
      wanted = M.keys keys' ++ filter (`M.notMember` keys') ends
      go = do
        pressed <- readKey wanted
        case pressed of
          KeyRead k | Just act <- M.lookup k keys' -> do
            when (after == Once) gone
            void (userCode act)
            when (after == Stay) go
          -- Any other key ends the group, unless it is one to stay in.
          OtherKey | after == Stay -> go
          _ -> gone
  now <- io getPOSIXTime
  io . tell "_CHORDS" $
    Object
      [ ("title", Text title'),
        ("stay", Flag (after == Stay)),
        ("at", Whole (floor (now * 1000))),
        ("keys", List [List [Text (unwords (map (spoken . fst) same)), Text what] | same@((_, what) : _) <- told])
      ]
  go
  where
    gone = io (tell "_CHORDS" (Object []))
    -- Neighbours with the same description share a line.
    told = groupBy ((==) `on` snd) [(key, what) | Chord key what _ <- cs]

-- | A key as the island writes it.
spoken :: String -> String
spoken key = case key of
  'S' : '-' : more -> "Shift " ++ spoken more
  "<Space>" -> "Space"
  "<Return>" -> "Enter"
  "<Left>" -> "←"
  "<Right>" -> "→"
  "<Up>" -> "↑"
  "<Down>" -> "↓"
  _ -> key
