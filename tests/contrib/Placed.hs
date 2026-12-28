{-# LANGUAGE GHC2021 #-}
-- | Where on the screen the things are that xmonad-contrib draws over the windows.  Each is drawn in a colour that nothing
-- else has, and the note says where that colour is, counted from the corner of the screen in use.  With SECOND=1600x1000 the
-- second screen is that one; it is moved to 1600, 300, so that neither side begins at 0, and every note has to stay the same.
module Main (main) where

import Data.Tree (Tree (Node))
import System.Environment (lookupEnv)
import Try
import XMonad
import qualified XMonad.Actions.EasyMotion as Easy
import qualified XMonad.Actions.GridSelect as Grid
import qualified XMonad.Actions.ShowText as ShowText
import qualified XMonad.Actions.TreeSelect as Tree
import qualified XMonad.Actions.WindowBringer as Bringer
import qualified XMonad.Prompt as P
import qualified XMonad.Prompt.Input as Input
import qualified XMonad.StackSet as W

main :: IO ()
main = xmonad (tryThem trials def {workspaces = map show [1 .. 9 :: Int], layoutHook = Tall 1 0.03 0.5, handleEventHook = ShowText.handleTimerEvent, terminal = "true"})

-- | Goes to the second screen, if there is one, with the first workspace; does it in the same moment, before the compositor
-- knows of that; and looks a little later.
drawn :: String -> X () -> X ()
drawn keys act = do
  second <- io (lookupEnv "SECOND_AT")
  whenJust second $ \_ -> screenWorkspace 1 >>= flip whenJust (windows . W.view) >> windows (W.greedyView "1")
  Rectangle x y _ _ <- gets (screenRect . W.screenDetail . W.current . windowset)
  spawn ("sleep 1.4; grim -s 1 -t ppm - | python3 \"$WHERE\" " ++ show x ++ " " ++ show y ++ " >>$TRIED 2>&1")
  typed "placed" (keys ++ " -s 1300 -k Escape")
  takes 2800
  act

colour :: String
colour = "#ff00ff"

prompt :: P.XPPosition -> X ()
prompt at = drawn "a" (Input.inputPromptWithCompl xp "pick" (P.mkComplFunFromList' xp ["alpha", "alpine"]) Input.?+ const (pure ()))
  where xp = def {P.font = "xft:monospace-14", P.position = at, P.height = 40, P.bgColor = colour, P.promptBorderWidth = 0}

trials :: [Try]
trials =
  [ try "Prompt" "Top, with its list" (prompt P.Top)
  , try "Prompt" "Bottom, with its list" (prompt P.Bottom)
  , try "Prompt" "CenteredAt 1/4 1/2, its list under it" (prompt (P.CenteredAt 0.25 0.5))
  , try "Prompt" "CenteredAt 3/4 1/2, its list over it" (prompt (P.CenteredAt 0.75 0.5))
  , try "GridSelect" "one cell, in the middle" (drawn "''" (() <$ Grid.gridselect (Grid.buildDefaultGSConfig (\_ _ -> pure (colour, "#000000"))) [("one", ())]))
  , try "TreeSelect" "the whole screen" (drawn "''" (Tree.treeselectAction Tree.tsDefaultConfig {Tree.ts_background = 0xffff00ff} [Node (Tree.TSNode "one" "" (pure ())) []]))
  , try "EasyMotion" "over all windows" (drawn "''" (iterate after (() <$ Easy.selectWindow def {Easy.bgCol = colour, Easy.borderPx = 0, Easy.cancelKey = xK_Escape, Easy.overlayF = Easy.fullSize}) !! 5)) -- once the windows are there
  , try "ShowText" "in the middle" (drawn "''" (ShowText.flashText def {ShowText.st_bg = colour, ShowText.st_font = "xft:monospace-30"} 3 "hello"))
  , try "WindowBringer" "gotoMenu, a menu that takes the last line: goes to d" (Bringer.gotoMenuArgs' "tail" ["-n", "1"])
  ]
