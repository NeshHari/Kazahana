-- | Topic spaces: a workspace for each thing you work on, with a folder and with what opens
-- there when it is empty. They are written here, so they are the same on every machine. The
-- config's own projects (M-C-o) do the same for workspaces you make as you go.
--
-- In xmonad.hs, with the other imports and in the list `parts`:
--
-- > import Topics (topicsPart)
-- > topicsPart,
--
-- Keys: M-M1-t chooses a topic, M-M1-S-t goes back to the one before
module Topics (topicsPart) where

import Custom.MyAsk (choose, question, row)
import Custom.MyPart
import Custom.MyPrograms (goTo)
import XMonad
import XMonad.Actions.DynamicWorkspaces (addHiddenWorkspace)
import XMonad.Actions.TopicSpace
import XMonad.StackSet qualified as W

-- | The name, the folder, and what opens there.
topics :: [TopicItem]
topics =
  [ inHome "web" (goTo "browser"),
    TI "config" "~/.config/xmonad" (terminalHere >> terminalHere),
    TI "downloads" "~/Downloads" terminalHere
  ]

topicConfig :: TopicConfig
topicConfig = def {topicDirs = tiDirs topics, topicActions = tiActions topics, defaultTopicAction = const (pure ())}

-- | A terminal in the folder of this topic.
terminalHere :: X ()
terminalHere = currentTopicDir topicConfig >>= \dir -> spawn ("cd " ++ dir ++ " && exec ~/scripts/terminal.sh")

-- | The desktop removes a named workspace once it is empty, so it may have to be made again.
go :: Topic -> X ()
go topic = addHiddenWorkspace topic >> switchTopic topicConfig topic

topicsPart :: Part
topicsPart =
  (part "topics")
    { changed = workspaceHistoryHook,
      binds =
        [ ("M-M1-t", question (choose "Go to a topic" "topic" [row (tiName t) (tiDir t) "folder" (go (tiName t)) | t <- topics])),
          ("M-M1-S-t", before)
        ]
    }
  where
    before = do
      here <- gets (W.currentTag . windowset)
      past <- workspaceHistory
      mapM_ go (take 1 [t | t <- past, t /= here, t `elem` topicNames topics])
