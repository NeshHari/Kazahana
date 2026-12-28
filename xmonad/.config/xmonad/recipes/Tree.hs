-- | TreeSelect: a menu with branches, for what you do too seldom to keep a key for.
--
-- In xmonad.hs, with the other imports and in the list `parts`:
--
-- > import Tree (treePart)
-- > treePart,
--
-- Keys: M-M1-a opens it. Then the arrows or h, j, k, l, Return, and Escape
module Tree (treePart) where

import Custom.MyPart
import Custom.MyPrograms (goTo, inTerminal)
import Data.Tree (Tree (..))
import Look (tree)
import XMonad
import XMonad.Actions.TreeSelect
import XMonad.Actions.WithAll (killOthers, sinkAll)

-- | Each line has a name, a word about it, and what it does. A branch usually does nothing.
menu :: [Tree (TSNode (X ()))]
menu =
  [ branch
      "Programs"
      [ leaf "Browser" "" (goTo "browser"),
        leaf "Editor" "" (goTo "editor"),
        leaf "Terminal" "" (goTo "terminal")
      ],
    branch
      "Windows here"
      [ leaf "All into the tiles" "none floats after that" sinkAll,
        leaf "Close the others" "all but the one in use" killOthers
      ],
    branch
      "Layout"
      [leaf l "" (sendMessage (JumpToLayout l)) | l <- ["Tall", "BSP", "Tabs", "Middle", "Grid", "Pair", "Strip"]],
    leaf "The config" "in the editor" (spawn (inTerminal "desk.config" "nvim ~/.config/xmonad/xmonad.hs"))
  ]
  where
    leaf name' about act = Node (TSNode name' about act) []
    branch name' = Node (TSNode name' "" (pure ()))

treePart :: Part
treePart = (part "tree") {binds = [("M-M1-a", treeselectAction tree menu)]}
