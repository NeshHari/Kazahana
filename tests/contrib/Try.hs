{-# LANGUAGE GHC2021 #-}
{-# LANGUAGE TupleSections #-}
-- | Shared by the trials of xmonad-contrib: put the desktop into a known state,
-- do one thing, record the result.  See tests/contrib/run.
module Try (Try (..), tryThem, try, tryIn, named, windowsNamed, note, home, after, typed, takes) where

import Control.Concurrent (forkIO, newEmptyMVar, putMVar, takeMVar, threadDelay)
import Control.Monad (forM, forM_, void)
import Data.IORef (IORef, atomicModifyIORef', newIORef)
import Data.List (intercalate, isInfixOf, sortOn)
import qualified Data.Map as M
import Data.Maybe (fromMaybe)
import qualified Data.Set as S
import System.Environment (lookupEnv)
import System.IO.Unsafe (unsafePerformIO)
import System.Timeout (timeout)
import XMonad
import XMonad.River (pointerPosition, postAction, windowRect)
import qualified XMonad.StackSet as W

-- | The module, what is done with it, in which layout, and the thing itself.
data Try = Try {part :: String, what :: String, under :: Layout Window, does :: X ()}

try :: String -> String -> X () -> Try
try m w = Try m w (Layout (Tall 1 0.03 0.5))

tryIn :: (LayoutClass l Window, Read (l Window)) => l Window -> String -> String -> X () -> Try
tryIn l m w = Try m w (Layout l)

-- | Every window there is, also those that a layout took out of the window set.
windowsNamed :: X [(String, Window)]
windowsNamed = gets (W.allWindows . windowset) >>= mapM (\w -> (, w) <$> runQuery title w) >>= \now ->
  io (atomicModifyIORef' seen (\old -> let new = M.union (M.fromList now) old in (new, M.toList new)))

seen :: IORef (M.Map String Window)
seen = unsafePerformIO (newIORef M.empty)
{-# NOINLINE seen #-}

named :: String -> (Window -> X ()) -> X ()
named n f = windowsNamed >>= maybe (pure ()) f . lookup n

-- | The four windows the trials play with; others are left out of the reset.
home :: [String]
home = words "a b c d"

-- | Adds a line of the trial's own to the record.
note :: String -> X ()
note s = io (lookupEnv "TRIED" >>= \f -> appendFile (fromMaybe "/tmp/tried" f) ("  note: " ++ s ++ "\n"))

-- | Milliseconds to wait for what this trial has started.
takes :: Int -> X ()
takes ms = io (atomicModifyIORef' patience (\had -> (max had (ms * 1000), ())))

patience :: IORef Int
patience = unsafePerformIO (newIORef 0)
{-# NOINLINE patience #-}

-- | A moment later, as a second key would be.
after :: X () -> X ()
after act = ask >>= \conf -> void . io . forkIO $ threadDelay 60000 >> postAction conf act

-- | A moment later, a picture and then keys, as arguments for wtype.  Most
-- programs miss the first key of a new keyboard, so that one is Shift.
typed :: String -> String -> X ()
typed name keys = takes 1400 >> spawn ("sleep 0.5; [ -z \"$SHOTS\" ] || grim \"$SHOTS\"/" ++ name ++ ".png; wtype -k Shift_L -s 120 " ++ keys)

-- | All four windows on the first workspace, tiled, the first focused.
afresh :: Layout Window -> X ()
afresh l = do
  -- As setLayout does: decorations and the like go with the layout.
  broadcastMessage ReleaseResources
  gets (W.allWindows . windowset) >>= mapM_ (\w -> runQuery title w >>= \n -> if n `elem` home then pure () else killWindow w)
  ws <- windowsNamed
  tags <- asks (workspaces . config)
  let four = [w | (n, w) <- ws, n `elem` home]
      spaces = [W.Workspace t l (if i == (0 :: Int) then W.differentiate four else Nothing) | (i, t) <- zip [0 ..] tags]
  windows $ \old ->
    let screens' = zipWith (\s w -> s {W.workspace = w}) (sortOn W.screen (W.screens old)) spaces
     in case screens' of
          s : ss -> W.StackSet s ss (drop (length screens') spaces) M.empty
          [] -> old

-- | The focus and the place of every window: @a\@1:x,y,w,h@, with @~@ if floating.
line :: X String
line = do
  st <- gets windowset
  up <- gets mapped
  ws <- windowsNamed
  each <- forM ws $ \(n, w) -> do
    r <- windowRect w
    let place = case r of
          _ | w `S.notMember` up -> ":hidden"
          Just (Rectangle x y a b) -> ":" ++ intercalate "," [show x, show y, show a, show b]
          Nothing -> ":nowhere"
    pure (n ++ "@" ++ fromMaybe "-" (W.findTag w st) ++ (if M.member w (W.floating st) then "~" else "") ++ place)
  f <- maybe (pure "-") (runQuery title) (W.peek st)
  at <- pointerPosition
  let order = concat [n | w <- W.index st, (n, w') <- ws, w == w']
  pure . unwords $ ["focus=" ++ f, "ws=" ++ W.currentTag st, "order=" ++ order] ++ each ++ ["pointer=" ++ maybe "-" show at]

-- | A config that runs the trials one after another once the windows are there
-- (only those that match a word in $ONLY), and writes to $TRIED for each
-- @module | what | before | after@.
tryThem :: [Try] -> XConfig l -> XConfig l
tryThem tries c = c {startupHook = startupHook c >> begin}
  where
    begin = do
      conf <- ask
      only <- io (fromMaybe "" <$> lookupEnv "ONLY")
      out <- io (fromMaybe "/tmp/tried" <$> lookupEnv "TRIED")
      shots <- io (lookupEnv "SHOTS")
      pause <- io (maybe 150000 read <$> lookupEnv "PAUSE")
      -- The result of an action, unless xmonad hangs for three seconds.
      let asked act = do
            box <- newEmptyMVar
            postAction conf ((act >>= io . putMVar box . Right) `catchX` io (putMVar box (Left ())))
            fromMaybe (Left ()) <$> timeout 3000000 (takeMVar box)
          there = asked (length . filter ((`elem` home) . fst) <$> windowsNamed) >>= \n -> if n == Right 4 then pure () else threadDelay 100000 >> there
          say = appendFile out . (++ "\n") . intercalate " | "
      void . io . forkIO $ do
        there
        forM_ [t | t <- tries, null (words only) || any (`isInfixOf` (part t ++ " " ++ what t)) (words only)] $ \t -> do
          _ <- asked (afresh (under t))
          threadDelay pause
          before <- asked line
          done <- asked (does t)
          more <- atomicModifyIORef' patience (0,)
          threadDelay (pause + more)
          after <- asked line
          forM_ shots $ \dir -> spawn ("grim '" ++ dir ++ "/" ++ map (\ch -> if ch `elem` " /'," then '-' else ch) (part t ++ "-" ++ what t) ++ ".png'") >> threadDelay 350000
          say [part t, what t, either (const "THREW") id before, if done == Left () then "THREW " ++ either (const "") id after else either (const "THREW") id after]
        say ["DONE"]
