-- | Talking to the island, the shell in ~/.config/quickshell/island. It watches
-- files that xmonad writes and answers over a socket, so nothing is spawned and
-- nothing polls.
module Custom.MyIsland
  ( island,
    orIsland,
    carry,
    tell,
    announce,
    publishDesk,
    shared,
    islandPart,
  )
where

import Custom.MyAccent (Accent (..))
import Custom.MyDesk
import Custom.MyLayoutRoom (setRail)
import Custom.MyNumbers (numbersIn)
import Custom.MyPart
import Custom.MyTerminal (programName)
import Control.Exception (IOException, try)
import Control.Monad (forM, unless, void, when)
import Data.ByteString.Char8 qualified as B8
import Data.Char (isDigit)
import Data.IORef
import Data.List (elemIndex, partition, sortOn)
import Data.Map.Strict qualified as M
import Data.Time.Clock.POSIX (getPOSIXTime)
import System.Directory (createDirectoryIfMissing, findExecutable, renameFile)
import System.Environment (lookupEnv)
import System.FilePath (takeDirectory, (</>))
import System.IO
import System.IO.Unsafe (unsafePerformIO)
import XMonad
import XMonad.Actions.WorkspaceNames (getWorkspaceName)
import XMonad.Hooks.Modal (logMode)
import XMonad.Prelude (catMaybes, fromMaybe)
import XMonad.Hooks.ManageHelpers (pid)
import XMonad.Hooks.UrgencyHook (readUrgents)
import XMonad.River (holdKeysFor, setFocusedBorderColor, windowRect)
import XMonad.River.State (RiverState (..))
import XMonad.River.Types (RiverWindow (..))
import XMonad.StackSet qualified as W
import XMonad.Util.ExtensibleState qualified as XS
import XMonad.Util.Minimize (Minimized (..))
import XMonad.Util.NamedScratchpad (scratchpadWorkspaceTag)

-- | Opens a panel of the island, or gives it a command. An island that is just
-- restarting acts on it when it is back, unless the command is too old by then.
--
-- The file has the last eight commands, one on each line with its time, so that
-- the island sees both of two in quick succession. No two have the same time.
-- Watari writes the same file (bridge.rs).
--
-- You can type as soon as you have opened something: the keys are held until the
-- island has the keyboard, and do not go to the window below.
island :: String -> X ()
island what = unless (takeWhile (/= ' ') what `elem` opensNothing) (holdKeysFor "island") >> tellIsland what

-- | The commands that open no panel: those that Desk.qml calls "said", without "menu",
-- which opens the launcher. tests/check/contracts compares the two lists.
opensNothing :: [String]
opensNothing = words "side hide unfold volume mute brightness play next previous dismiss theme accent pointer living water typing sounds awake shot record curtain covered layout hyper wells leaves"

tellIsland :: String -> X ()
tellIsland what = io $ do
  now <- moment
  before <- either nothing pure =<< try (B8.readFile =<< shared "_ISLAND")
  let kept = lastOf 7 . filter (B8.isInfixOf (B8.pack " @")) $ B8.lines before
      stamp = maybe 0 fst . B8.readInteger . snd . B8.breakEnd (== '@')
      new = maximum (now : map ((+ 1) . stamp) kept)
  announce "_ISLAND" (B8.unpack (B8.unlines kept) ++ what ++ " @" ++ show new)
  where
    lastOf n l = drop (length l - n) l
    nothing :: IOException -> IO B8.ByteString
    nothing _ = pure B8.empty

-- | An action that needs a program, or the island's panel if it is not installed.
orIsland :: String -> String -> X () -> X ()
orIsland program own act = io (findExecutable program) >>= maybe (island own) (const act)

-- | The drag of a tile has its own file: positions arrive at pointer speed, and no
-- other command may come between them and the last one, the release.
carry :: String -> X ()
carry = signalFile "_CARRY"

signalFile :: String -> String -> X ()
signalFile path what = io $ do
  -- The time tells the same message sent twice apart, and lets an island that
  -- starts later see that a message is old.
  now <- moment
  announce path (what ++ " @" ++ show now)

moment :: IO Integer
moment = floor . (* 1000) <$> getPOSIXTime

-- | Writes everything the island shows of the desktop, if it has changed.
publishDesk :: X ()
publishDesk = do
  seen <- lookAround
  io $ do
    modifyIORef' lastFronts (nextFront seen)
    text <- (\was -> render (desk seen {fronts' = was})) <$> readIORef lastFronts
    old <- readIORef lastDesk
    unless (old == text) $ writeIORef lastDesk text >> announce "_DESK" text

lookAround :: X Desk
lookAround = do
  laidOut <- layOutUnseen
  set <- gets windowset
  urgent <- readUrgents
  away <- XS.gets minimizedStack
  mode <- logMode
  names <- asks (workspaces . config)
  -- The compositor's identifiers for the windows, which other programs know too.
  known <- io . readIORef =<< asks (riverWindows . riverState)
  laid <- M.fromList . catMaybes <$> mapM (\w -> fmap ((,) w) <$> windowRect w) (W.allWindows set)
  -- A floating window may take less room than it was given, as Utakata does with a short note.
  let seen = M.mapWithKey (\w r -> if M.member w (W.floating set) then maybe r (taken r) (M.lookup w known) else r) laid
  void $ XS.modified (\(Places before) -> Places (M.filterWithKey (\w _ -> W.member w set) (M.unions [seen, laidOut, before])))
  Places places <- XS.get
  -- Workspaces you named come last, always in the same order: a click in the
  -- island sends only the number.
  let order ws = (fromMaybe maxBound (elemIndex (W.tag ws) names), W.tag ws)
      (pads, shown) = partition ((== scratchpadWorkspaceTag) . W.tag) (W.workspaces set)
      sorted = sortOn order shown
      index s = fromMaybe 0 (elemIndex (W.tag (W.workspace s)) (map W.tag sorted))
      screens = sortOn W.screen (W.screens set)
      window front w = do
        what <- runQuery programName w
        title' <- runQuery title w
        number <- runQuery pid w
        pure
          Win
            { ident = filter isDigit (show w),
              app = what,
              called = title',
              process = toInteger <$> number,
              shot = B8.unpack <$> (rwIdentifier =<< M.lookup w known),
              place = M.lookup w places,
              marks =
                [ m
                  | (m, True) <-
                      [ ("focus", W.peek set == Just w),
                        ("front", front == Just w),
                        ("urgent", w `elem` urgent),
                        ("min", w `elem` away),
                        ("float", M.member w (W.floating set))
                      ]
                ]
            }
      space ws = do
        label <- getWorkspaceName (W.tag ws)
        count <- numbersIn (W.layout ws)
        ws' <- mapM (window (W.focus <$> W.stack ws)) (W.integrate' (W.stack ws))
        pure Space {tag' = W.tag ws, label' = label, layoutOf = description (W.layout ws), numbersOf = count, wins = ws'}
  spaces' <- mapM space sorted
  waiting' <- mapM (window Nothing) (concatMap (W.integrate' . W.stack) pads)
  pure
    Desk
      { since = began,
        screens' = [Screen' (screenRect (W.screenDetail s)) (index s) | s <- screens],
        inUse = fromMaybe 0 (elemIndex (W.screen (W.current set)) (map W.screen screens)),
        layoutNow = description (W.layout (W.workspace (W.current set))),
        modeNow = mode,
        spaces = spaces',
        waiting = waiting',
        fronts' = (0, [])
      }

-- | The part of its room that a window takes: as much smaller, or larger, as the size
-- it has differs from the size it was asked for. The border is in neither of the two.
taken :: Rectangle -> RiverWindow -> Rectangle
taken (Rectangle x y w h) known = case (rwProposed known, rwDimensions known) of
  (Just (pw, ph), (rw, rh)) | rw > 0 && rh > 0 -> Rectangle x y (by w (rw - pw)) (by h (rh - ph))
  _ -> Rectangle x y w h
  where
    by size more = fromIntegral (max 1 (toInteger size + toInteger more))

-- | Where the windows of the hidden workspaces will be once they are shown. A
-- window sent to another workspace has its place there at once, and those it left
-- close up. Only for workspaces that have changed since they were last laid out;
-- the layout is told to hide again, as when one leaves a workspace.
layOutUnseen :: X (M.Map Window Rectangle)
layOutUnseen = do
  set <- gets windowset
  let looks area ws = (W.integrate' (W.stack ws), description (W.layout ws), area)
      inSight = M.fromList [(W.tag ws, looks (screenRect (W.screenDetail s)) ws) | s <- W.screens set, let ws = W.workspace s]
      rect = screenRect (W.screenDetail (W.current set))
      unseen = M.fromList [(W.tag ws, (ws, looks rect ws)) | ws <- W.hidden set, W.tag ws /= scratchpadWorkspaceTag]
  known <- io (readIORef lastLooks)
  let changed = M.filterWithKey (\tag (_, now) -> M.lookup tag known /= Just now) unseen
  io (writeIORef lastLooks (M.union inSight (M.map snd unseen)))
  fmap M.unions . forM (M.elems changed) $ \(ws, _) -> do
    let tiled = ws {W.stack = W.stack ws >>= W.filter (`M.notMember` W.floating set)}
    (at, new) <- if null (W.integrate' (W.stack tiled)) then pure ([], Nothing) else runLayout tiled rect `catchX` pure ([], Nothing)
    whenJust new $ \layout' -> do
      updateLayout (W.tag ws) (Just layout')
      sendMessageWithNoRefresh Hide ws {W.layout = layout'}
    pure (M.fromList [(w, r) | (w, r) <- at, w `elem` W.integrate' (W.stack ws)])

-- | The windows, the layout and the screen of each workspace when it was last laid out.
{-# NOINLINE lastLooks #-}
lastLooks :: IORef (M.Map WorkspaceId ([Window], String, Rectangle))
lastLooks = unsafePerformIO (newIORef M.empty)

-- | Where each window is, or was when it was last visible. Kept over M-q, so that
-- the previews of hidden workspaces stay right.
newtype Places = Places (M.Map Window Rectangle) deriving (Eq, Read, Show)

instance ExtensionClass Places where
  initialValue = Places M.empty
  extensionType = PersistentExtension

{-# NOINLINE lastFronts #-}
lastFronts :: IORef (Integer, [String])
lastFronts = unsafePerformIO (newIORef (0, []))

-- | When this xmonad first said something. After a restart it is another moment, and
-- the island says again what may have been lost in between (Desk.qml, "returned").
{-# NOINLINE began #-}
began :: Integer
began = unsafePerformIO moment

{-# NOINLINE lastDesk #-}
lastDesk :: IORef String
lastDesk = unsafePerformIO (newIORef "")

islandPart :: Part
islandPart =
  (part "island")
    { starts = islandStartupHook,
      hears = [("_ISLAND_RAIL", rail), ("_ISLAND_ACCENT", accent)]
    }
  where
    rail edge = setRail (edge == ["1"])
    accent ws = do
      Accent before <- XS.get
      known <- setFocusedBorderColor (unwords ws)
      -- The refresh gives it to the tabs, see dress in MyAir.
      when (known && unwords ws /= before) $ XS.put (Accent (unwords ws)) >> refresh

islandStartupHook :: X ()
islandStartupHook = do
  Accent colour <- XS.get
  unless (null colour) $ void (setFocusedBorderColor colour)

-- | Writes $XDG_RUNTIME_DIR/xmonad/NAME as JSON, for the island to watch.
tell :: String -> Json -> IO ()
tell what = announce what . render

-- | Renames the file into place, so that a half-written one is never read.
announce :: String -> String -> IO ()
announce name text = do
  path <- shared name
  createDirectoryIfMissing True (takeDirectory path)
  withFile (path ++ ".new") WriteMode $ \h -> hSetEncoding h utf8 >> hPutStr h (text ++ "\n")
  renameFile (path ++ ".new") path

shared :: String -> IO FilePath
shared name = (</> ("xmonad" </> name)) . fromMaybe "/tmp" <$> lookupEnv "XDG_RUNTIME_DIR"
