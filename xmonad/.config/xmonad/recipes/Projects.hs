-- | Dynamic projects: a workspace with a folder, in which every program you start begins, and with
-- a hook that starts the first ones. A name that is not in the list makes a new project.
-- It has to stand after `workspacesPart`, which sets the folder too: the last one wins.
--
-- In xmonad.hs, with the other imports and in the list `parts`:
--
-- > import Projects (projectsPart)
-- > projectsPart,
--
-- Keys: M-M1-w goes to a project (Tab completes, M-M1-S-w takes the window along)
module Projects (projectsPart) where

import Custom.MyPart
import Look (prompt)
import XMonad
import XMonad.Actions.DynamicProjects
import XMonad.Prompt (XPConfig (..))

projects :: [Project]
projects =
  [ Project {projectName = "write", projectDirectory = "~/Documents", projectStartHook = Just (spawn "~/scripts/terminal.sh")},
    Project {projectName = "photos", projectDirectory = "~/Pictures", projectStartHook = Nothing}
  ]

projectsPart :: Part
projectsPart =
  (part "projects")
    { starts = startupHook hooks,
      changed = logHook hooks,
      binds = [("M-M1-w", switchProjectPrompt open), ("M-M1-S-w", shiftToProjectPrompt open)]
    }
  where
    -- What you wrote counts, or a new project could not be called "rite".
    -- NSP is where hidden scratchpads are, not a place to go to.
    open = prompt {alwaysHighlight = False, searchPredicate = \typed name -> name /= "NSP" && searchPredicate prompt typed name}
    -- contrib gives them only as a change to a whole config, so take them out of one.
    hooks = dynamicProjects projects def
