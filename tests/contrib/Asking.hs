{-# LANGUAGE GHC2021 #-}
-- | Everything in xmonad-contrib that asks the user: prompts, menus, grids, key chords and
-- the mouse.  Real keys are pressed, by wtype.
module Main (main) where

import qualified Data.Map as M
import Control.Monad (when)
import Data.Tree (Tree (Node))
import System.Environment (getEnv)
import Try
import XMonad
import qualified XMonad.StackSet as W
import qualified XMonad.Actions.DynamicWorkspaces as Dynamic
import qualified XMonad.Actions.CycleRecentWS as Recent
import qualified XMonad.Actions.CycleWindows as CycleWindows
import qualified XMonad.Actions.CycleWorkspaceByScreen as ByScreen
import qualified XMonad.Actions.EasyMotion as Easy
import qualified XMonad.Actions.GridSelect as Grid
import qualified XMonad.Actions.KeyRemap as Remap
import qualified XMonad.Actions.Launcher as Launcher
import qualified XMonad.Actions.MostRecentlyUsed as MRU
import qualified XMonad.Actions.Prefix as Prefix
import qualified XMonad.Actions.Repeatable as Repeatable
import qualified XMonad.Actions.Search as Search
import qualified XMonad.Actions.ShowText as ShowText
import qualified XMonad.Actions.Submap as Submap
import qualified XMonad.Actions.TreeSelect as Tree
import qualified XMonad.Actions.UpKeys as UpKeys
import qualified XMonad.Actions.WindowMenu as WindowMenu
import qualified XMonad.Actions.WindowNavigation as WNav
import qualified XMonad.Prompt as P
import qualified XMonad.Prompt.AppLauncher as AppLauncher
import qualified XMonad.Prompt.AppendFile as AppendFile
import qualified XMonad.Prompt.ConfirmPrompt as Confirm
import qualified XMonad.Prompt.DirExec as DirExec
import qualified XMonad.Prompt.Directory as Directory
import qualified XMonad.Prompt.Email as Email
import qualified XMonad.Prompt.FuzzyMatch as Fuzzy
import qualified XMonad.Prompt.Input as Input
import qualified XMonad.Prompt.Layout as Layout
import qualified XMonad.Prompt.Man as Man
import qualified XMonad.Prompt.OrgMode as Org
import qualified XMonad.Prompt.Pass as Pass
import qualified XMonad.Prompt.RunOrRaise as RunOrRaise
import qualified XMonad.Prompt.Shell as Shell
import qualified XMonad.Prompt.Ssh as Ssh
import qualified XMonad.Prompt.Theme as Theme
import qualified XMonad.Prompt.Unicode as Unicode
import qualified XMonad.Prompt.Window as Window
import qualified XMonad.Prompt.Workspace as Workspace
import qualified XMonad.Prompt.XMonad as XPrompt
import qualified XMonad.Prompt.Zsh as Zsh
import qualified XMonad.Util.EZConfig as EZ
import qualified XMonad.Hooks.WorkspaceHistory as History
import qualified XMonad.Util.Grab as Grab
import qualified XMonad.Util.NamedActions as Actions
import qualified XMonad.Util.Paste as Paste

-- | A prompt that writes into this file of the trials' own home, and then what is in it.
inHome :: (FilePath -> X ()) -> FilePath -> X ()
inHome ask' file = io (getEnv "HOME") >>= ask' . (++ "/" ++ file) >> spawn ("sleep 1.6; echo \"  note: the file has $(cat $HOME/" ++ file ++ ")\" >>$TRIED")

xp :: P.XPConfig
xp = def {P.font = "xft:monospace-14", P.position = P.Top, P.height = 40}

main :: IO ()
main = do
  conf <- WNav.withWindowNavigation (xK_w, xK_a, xK_s, xK_d) base
  xmonad (tryThem trials conf)
  where
    at w = gets windowset >>= \ws -> note (w ++ ": on " ++ W.currentTag ws ++ ", hidden " ++ concatMap W.tag (W.hidden ws))
    base = UpKeys.useUpKeys def {UpKeys.grabKeys = True, UpKeys.upKeys = M.fromList [((mod4Mask, xK_o), note "o let go")]}
      . Actions.addDescrKeys' ((mod4Mask, xK_F1), Actions.xMessage) (const [((mod4Mask, xK_b), Actions.addName "says" (said "named"))])
      . MRU.configureMRU . Prefix.useDefaultPrefixArgument
      $ def {workspaces = map show [1 .. 9 :: Int], modMask = mod4Mask, layoutHook = Tall 1 0.03 0.5, handleEventHook = ShowText.handleTimerEvent, logHook = History.workspaceHistoryHook, terminal = "true"}
        `EZ.additionalKeysP` ([("M-y", MRU.mostRecentlyUsed [xK_Super_L] xK_y), ("M-o", note "o pressed"), ("M-z", gets (W.currentTag . windowset) >>= \t -> note ("z on " ++ t)), ("M-x", Prefix.withPrefixArgument (note . show))]
          ++ [("M-c", CycleWindows.cycleRecentWindows [xK_Super_L] xK_c xK_v), ("M-r", Recent.cycleRecentWS [xK_Super_L] xK_r xK_t), ("M-g", Repeatable.repeatable [xK_Super_L] xK_g (\t k -> when (t == keyPress && k == xK_g) (windows (W.view "7")))), ("M-n", ByScreen.cycleWorkspaceOnCurrentScreen [xK_Super_L] xK_n xK_p)])

-- | Records the answer.
said :: String -> X ()
said = note . ("answer: " ++)

-- | Keys with Super held for a while, as in Alt-Tab, and with Super released at once.
held, quick :: String -> String
held keys = "-M logo -s 80 " ++ keys ++ " -s 200 -m logo"
quick key = "-M logo -k " ++ key ++ " -m logo"

-- | Focuses c and then d; visits 3 and then 4.
used, visited :: X ()
used = named "c" focus >> after (named "d" focus)
visited = windows (W.view "3") >> after (windows (W.view "4"))

trials :: [Try]
trials =
  [ try "Prompt.Input" "abc" (typed "input" "abc -k Return" >> (Input.inputPrompt xp "name" Input.?+ said))
  , try "Prompt" "a word, back, history" (typed "history" "-k Up -k Return" >> (Input.inputPrompt xp "name" Input.?+ said))
  , try "Prompt" "completion by Tab" (typed "complete" "al -k Tab -k Return" >> (Input.inputPromptWithCompl xp "pick" (P.mkComplFunFromList' xp ["alpha", "beta", "alpine"]) Input.?+ said))
  , try "Prompt" "Escape" (typed "escape" "ab -k Escape" >> (Input.inputPrompt xp "name" Input.?+ said))
  , try "Prompt.FuzzyMatch" "aa" (typed "fuzzy" "aa -k Tab -k Return" >> (Input.inputPromptWithCompl xp {P.searchPredicate = Fuzzy.fuzzyMatch, P.sorter = Fuzzy.fuzzySort} "pick" (P.mkComplFunFromList' xp ["banana", "apple"]) Input.?+ said))
  , try "Prompt.ConfirmPrompt" "Return" (typed "confirm" "-k Return" >> Confirm.confirmPrompt xp "sure" (said "yes"))
  , try "Prompt.Window" "c, by name" (typed "window" "c -k Return" >> Window.windowPrompt xp {P.autoComplete = Nothing} Window.Goto Window.allWindows)
  , try "Prompt.Workspace" "3" (typed "workspace" "3 -k Return" >> Workspace.workspacePrompt xp (windows . W.view))
  , try "Prompt.XMonad" "run one" (typed "xmonad" "hello -k Return" >> XPrompt.xmonadPromptC [("hello", said "hello")] xp)
  , try "Prompt.Layout" "Tall" (typed "layout" "Tall -k Return" >> Layout.layoutPrompt xp)
  , try "Prompt.Shell" "a command" (typed "shell" "'echo \"  note: ran\" >>$TRIED' -k Return" >> Shell.shellPrompt xp)
  , try "Prompt.RunOrRaise" "opens" (typed "runorraise" "true -k Return" >> RunOrRaise.runOrRaisePrompt xp)
  , try "Prompt.AppendFile" "a line" (typed "append" "word -k Return" >> inHome (AppendFile.appendFilePrompt xp) "lines")
  , try "Prompt.AppLauncher" "true x" (typed "applauncher" "x -k Return" >> AppLauncher.launchApp xp "true")
  , try "Prompt.DirExec" "lists a folder" (typed "direxec" "-k Escape" >> DirExec.dirExecPrompt xp spawn "/bin")
  , try "Prompt.Directory" "/tmp" (typed "directory" "/tmp -k Return" >> Directory.directoryPrompt xp "dir" said)
  , try "Prompt.Email" "opens" (typed "email" "-k Escape" >> Email.emailPrompt xp ["nobody"])
  , try "Prompt.Man" "opens" (typed "man" "-k Escape" >> Man.manPrompt xp)
  , try "Prompt.OrgMode" "a note" (typed "org" "word -k Return" >> inHome (Org.orgPrompt xp "TODO") "org")
  , try "Prompt.Pass" "opens" (typed "pass" "-k Escape" >> Pass.passPrompt xp)
  , try "Prompt.Ssh" "opens" (typed "ssh" "-k Escape" >> Ssh.sshPrompt xp)
  , try "Prompt.Theme" "opens" (typed "theme" "-k Escape" >> Theme.themePrompt xp)
  , try "Prompt.Unicode" "without its list" (typed "unicode" "-k Escape" >> Unicode.unicodePrompt "/nowhere" xp)
  , try "Prompt.Zsh" "opens" (typed "zsh" "-k Escape" >> Zsh.zshPrompt xp "/nowhere")
  , try "Launcher" "calc" (typed "launcher" "-k Escape" >> Launcher.launcherPrompt xp (Launcher.defaultLauncherModes (Launcher.LauncherConfig {Launcher.pathToHoogle = "true", Launcher.browser = "true"})))
  , try "Search" "opens a page" (typed "search" "word -k Return" >> Search.promptSearchBrowser xp "true" Search.wikipedia)
  , try "DynamicWorkspaces" "addWorkspacePrompt" (typed "addws" "new -k Return" >> Dynamic.addWorkspacePrompt xp)
  , try "GridSelect" "right, Return" (typed "grid" "-k Right -k Return" >> Grid.goToSelected def)
  , try "GridSelect" "of words" (typed "grid-words" "-k Return" >> Grid.gridselect def [("one", "one"), ("two", "two")] >>= said . show)
  , try "TreeSelect" "down, Return" (typed "tree" "-k Down -k Return" >> Tree.treeselectAction def [Node (Tree.TSNode "one" "" (said "one")) [], Node (Tree.TSNode "two" "" (said "two")) []])
  , try "EasyMotion" "the letter of a window" (typed "easy" "-k d" >> Easy.selectWindow def >>= maybe (said "none") focus)
  , try "WindowMenu" "opens" (typed "windowmenu" "-k Escape" >> WindowMenu.windowMenu)
  , try "Submap" "x" (typed "submap" "-k x" >> Submap.submap (M.fromList [((0, xK_x), said "x")]))
  , try "Submap" "visualSubmap" (typed "visual" "-k x" >> Submap.visualSubmap def (M.fromList [((0, xK_x), Submap.subName "says x" (said "x"))]))
  , try "Prefix" "C-u, M-x" (typed "prefix" "-M ctrl -k u -s 50 -m ctrl -M logo -k x -m logo")
  , try "UpKeys" "M-o" (typed "upkeys" "-M logo -k o -s 50 -m logo")
  , try "MostRecentlyUsed" "c, d, then M-y y" (used >> typed "mru" (held "-k y -s 80 -k y"))
  , try "MostRecentlyUsed" "c, d, then a quick M-y" (used >> typed "mru-quick" (quick "y"))
  , try "CycleWindows" "cycleRecentWindows" (used >> typed "cycle" (held "-k c -s 80 -k c"))
  , try "CycleWindows" "a quick M-c" (used >> typed "cycle-quick" (quick "c"))
  , try "Repeatable" "each key it hears of" (visited >> typed "repeatable" (quick "g"))
  , try "CycleRecentWS" "a plain key on an empty workspace" (visited >> typed "empty" "-M logo -k z -s 50 -m logo")
  , try "CycleRecentWS" "with windows: d on 3, c on 4, then M-r" (named "d" (windows . W.shiftWin "3") >> named "c" (windows . W.shiftWin "4") >> visited >> typed "recentws-full" (held "-k r") >> takes 1700)
  , try "CycleRecentWS" "3, 4, then M-r" (visited >> typed "recentws" (held "-k r"))
  , try "CycleRecentWS" "3, 4, then a quick M-r" (visited >> typed "recentws-quick" (quick "r"))
  , try "CycleWorkspaceByScreen" "3, 4, then M-n" (visited >> typed "byscreen" (held "-k n"))
  , try "CycleWorkspaceByScreen" "3, 4, then a quick M-n" (visited >> typed "byscreen-quick" (quick "n"))
  , try "Submap" "still answers after those" (typed "submap-after" "-k x" >> Submap.submap (M.fromList [((0, xK_x), said "x")]))
  , try "Repeatable" "used by the three above" (pure () <* pure Repeatable.repeatable)
  , try "WindowNavigation" "M-d, right" (typed "wnav" (held "-k d"))
  , try "ShowText" "flash" (ShowText.flashText def 1 "hello" >> typed "showtext" "''")
  , try "KeyRemap" "d with programmer's dvorak, then off" (named "a" focus >> Remap.setKeyRemap Remap.dvorakProgrammerKeyRemap >> typed "remap" "-k d; sleep 0.3; echo \"  note: a has $(cat $TYPED)\" >>$TRIED")
  , try "KeyRemap" "off" (Remap.setKeyRemap Remap.emptyKeyRemap)
  , try "NamedActions" "the list of keys" (typed "namedactions" "-M logo -k F1 -m logo; sleep 0.3; [ -z \"$SHOTS\" ] || grim $SHOTS/named-open.png; wtype -k Escape")
  , try "Grab" "grab" (Grab.grab [] >> note "nothing thrown")
  , try "Paste" "300 characters into a, more than are typed at a time" (named "a" focus >> Paste.pasteString (concat (replicate 30 "abcdefghi.")) >> takes 2500 >> spawn "sleep 2; echo \"  note: a has $(wc -c <$TYPED) characters, $(grep -o 'abcdefghi\\.' $TYPED | wc -l) times the ten\" >>$TRIED")
  , try "Paste" "hi into a" (named "a" focus >> Paste.pasteString "hi" >> takes 1500 >> spawn "sleep 1; echo \"  note: a has $(cat $TYPED)\" >>$TRIED")
  ]
