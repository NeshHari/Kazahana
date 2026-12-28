-- Topic spaces: every workspace is about one thing. It has a directory, and an
-- action that runs when you go there and it is empty.
module Custom.MyTopics where

import Custom.MyDecorations (myPromptConfig)
import XMonad
import XMonad.Actions.TopicSpace
import XMonad.Prompt.Workspace (workspacePrompt)
import XMonad.StackSet qualified as W
import XMonad.Util.NamedScratchpad (scratchpadWorkspaceTag)

myBrowser :: String
myBrowser = "firefox"

-- To add a topic, add a line: TI "name" "directory" (action).
-- M-1 to M-9 follow this order. The names also stand in polybar's config.ini.
myTopicItems :: [TopicItem]
myTopicItems =
  [ inHome "web" (spawn myBrowser),
    TI "code" "~/code" spawnTerminal,
    TI "dots" "~/.config/xmonad" spawnTerminal,
    inHome "music" (spawn "spotify"),
    inHome "chat" (spawn "discord")
  ]

myTopics :: [Topic]
myTopics = topicNames myTopicItems

myTopicConfig :: TopicConfig
myTopicConfig =
  def
    { topicDirs = tiDirs myTopicItems,
      topicActions = tiActions myTopicItems,
      defaultTopicAction = const (pure ()),
      defaultTopic = "web"
    }

-- A terminal in the directory of the current topic, or at home if there is none.
spawnTerminal :: X ()
spawnTerminal = do
  dir <- currentTopicDir myTopicConfig
  spawn $ "cd " ++ dir ++ " 2>/dev/null || cd; exec kitty"

goto :: Topic -> X ()
goto = switchTopic myTopicConfig

promptedGoto, promptedShift, runTopicAction :: X ()
promptedGoto = workspacePrompt myPromptConfig goto
promptedShift = workspacePrompt myPromptConfig (windows . W.shift)
runTopicAction = currentTopicAction myTopicConfig

-- Remembers which topics you were on. Scratchpads live on a workspace that is not one.
myTopicHistory :: X ()
myTopicHistory = workspaceHistoryHookExclude [scratchpadWorkspaceTag]
