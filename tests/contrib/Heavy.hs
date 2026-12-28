{-# LANGUAGE GHC2021 #-}
-- | The modules of xmonad-extras behind its flags: with_hint, which compiles while xmonad
-- runs, with_mpd, and with_hlist, which puts this config together.  The mpd is one of
-- tests/contrib/run's own.
module Main (main) where

import qualified Data.Map as M
import qualified Network.MPD as MPD
import Try
import XMonad
import qualified XMonad.Actions.Eval as Eval
import qualified XMonad.Config.Alt as Alt
import qualified XMonad.Hooks.EvalServer as Server
import qualified XMonad.Prompt as P
import qualified XMonad.Prompt.Eval as PEval
import qualified XMonad.Prompt.MPD as PMPD

main :: IO ()
main = do
  server <- Server.initEVData
  -- avoidStruts comes out as the outermost, wherever it stands here; a layout of its own by the order
  config <- Alt.runConfig' def (Alt.hEnd (Alt.hBuild
    (Alt.modify Alt.Workspaces (++ ["10"]))
    Alt.avoidStruts
    (Alt.add Alt.LayoutHook Full)
    (Alt.set Alt.LayoutHook (Tall 1 0.03 0.6))
    (Alt.set Alt.Terminal "a-terminal")))
  xmonad (tryThem (alt : trials) config {startupHook = Server.defaultServer server 4242, handleEventHook = Server.evalEventHook Server.defaultServerConfig server})

xp :: P.XPConfig
xp = def {P.font = "xft:Sans-14", P.position = P.CenteredAt 0.4 0.5, P.height = 40}

eval :: String -> X ()
eval s = Eval.evalExpressionWithReturn Eval.defaultEvalConfig {Eval.handleError = pure . show} s >>= note . take 300 . filter (/= '\n')

ask' :: String -> X ()
ask' s = takes 2500 >> spawn ("echo \"  note: the socket answers $(echo '" ++ s ++ "' | socat -t 5 - UNIX:$XDG_RUNTIME_DIR/xmonad/eval-4242 | head -c 200)\" >>$TRIED")

playing :: X ()
playing = takes 500 >> after (io (MPD.withMPD (map MPD.toString . concatMap (M.findWithDefault [] MPD.Title . MPD.sgTags) <$> MPD.playlistInfo Nothing)) >>= note . ("mpd has " ++) . show)

alt :: Try
alt = try "Config.Alt" "what the pieces made" $ do
  c <- asks config
  note (terminal c ++ ", workspaces " ++ unwords (workspaces c) ++ ", " ++ show (layoutHook c))

trials :: [Try]
trials =
  [ try "Eval" "return (1 + 1)" (eval "return (1 + 1)")
  , try "Eval" "the focused window's title" (eval "withWindowSet (maybe (return \"-\") (runQuery title) . W.peek)")
  , try "Eval" "windows (W.greedyView \"2\")" (eval "windows (W.greedyView \"2\")")
  , try "Eval" "sendMessage Shrink" (eval "sendMessage Shrink")
  , try "Eval" "it closes a new window" (takes 3500 >> spawn "WINDOW_TITLE=e qs -p $WINDOW & sleep 2; echo \"  note: $(for s in 'gets (W.index . windowset) >>= mapM (runQuery title)' 'withFocused killWindow'; do echo \"$s\" | socat -t 5 - UNIX:$XDG_RUNTIME_DIR/xmonad/eval-4242; done)\" >>$TRIED")
  , try "Eval" "what does not compile" (eval "windows 3")
  , try "EvalServer" "an answer" (ask' "gets (W.currentTag . windowset)")
  , try "EvalServer" "to workspace 3" (ask' "windows (W.greedyView \"3\")")
  , try "Prompt.Eval" "typed" (typed "evalprompt" "'return 42' -k Return" >> PEval.evalPromptWithOutput Eval.defaultEvalConfig xp (note . ("the prompt gives " ++)))
  , try "Prompt.MPD" "the album of an artist" (typed "mpdprompt" "Ada -k Return -s 700 Dusk -k Return" >> PMPD.addMatching MPD.withMPD xp [MPD.Artist, MPD.Album] >>= note . show . length >> playing)
  ]
