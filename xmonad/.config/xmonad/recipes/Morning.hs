-- | One key opens the programs of the day, each on its workspace. You can go on working
-- meanwhile: a window goes to its own place, however late it comes.
--
-- In xmonad.hs, with the other imports and in the list `parts`:
--
-- > import Morning (morningPart)
-- > morningPart,
--
-- Keys: M-M1-s
module Morning (morningPart) where

import Custom.MyPart
import Custom.MyPrograms (inTerminal)
import XMonad.Actions.SpawnOn (manageSpawn, spawnOn)

-- | The workspace and the command. A window is known by the process that was started, so a
-- program that hands over to one already running opens where you are instead.
programs :: [(String, String)]
programs =
  [ ("two", inTerminal "morning.files" "yazi"),
    ("three", inTerminal "morning.monitor" "btop")
  ]

morningPart :: Part
morningPart = (part "morning") {rules = manageSpawn, binds = [("M-M1-s", mapM_ (uncurry spawnOn) programs)]}
