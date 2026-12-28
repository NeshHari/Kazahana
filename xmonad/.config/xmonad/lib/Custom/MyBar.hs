-- | The island's strip: how high it is, and starting the island.
module Custom.MyBar (barPart, myBarRoom, myBarCommand) where

import Custom.MyIsland (publishDesk)
import Custom.MyLayoutRoom (Pixels)
import Custom.MyPart
import XMonad

-- | The height of the island's strip, as in Bar.qml (the item strip). Layouts
-- add their own gap below it.
myBarRoom :: Pixels
myBarRoom = 46

-- | Starts the island (~/.config/quickshell/island). Watari usually has it
-- running already, and then this does nothing.
myBarCommand :: String
myBarCommand = "~/scripts/shell.sh"

barPart :: Part
barPart =
  (part "bar")
    { changed = publishDesk,
      starts = spawn myBarCommand
    }
