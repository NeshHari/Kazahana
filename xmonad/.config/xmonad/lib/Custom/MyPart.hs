-- | A Part is one feature of this desktop, in one module: what it does at the start
-- and after each change, the events and messages it handles, its rules for new
-- windows, its keys and its modes. It leaves out what it does not need. xmonad.hs has the
-- list of all parts.
--
-- > clockPart :: Part
-- > clockPart = (part "clock") {hears = [("_CLOCK", \_ -> showClock)]}
--
-- A part that fails is logged in ~/.local/state/xw/xmonad.log and reported once on
-- the screen. The others keep running.
module Custom.MyPart (Part (..), part, withParts, heard, guarded) where

import Control.Exception qualified as E
import Control.Monad (when)
import Data.IORef
import Data.Monoid (All (..))
import Data.Set qualified as Set
import Data.Time.LocalTime (getZonedTime)
import System.Directory (XdgDirectory (XdgState), createDirectoryIfMissing, getXdgDirectory)
import System.Exit (ExitCode)
import System.IO (hPutStrLn, stderr)
import System.IO.Unsafe (unsafePerformIO)
import XMonad
import XMonad.Hooks.Modal (Mode, modal)
import XMonad.Util.EZConfig (additionalKeysP)
import XMonad.Util.River.Props (clientMessage)
import XMonad.Util.Run (safeSpawn)

data Part = Part
  { -- | Its name, for the log when it fails.
    name :: String,
    -- | Once xmonad has started, and again after M-q.
    starts :: X (),
    -- | After every change: a window came or went, the focus moved, another layout.
    changed :: X (),
    -- | Anything else that happens. Rarely needed: 'hears' is shorter.
    happens :: Event -> X All,
    -- | What other programs may say with @xmonad --send NAME WORDS@.
    hears :: [(String, [String] -> X ())],
    -- | Rules for new windows. If two parts have one for the same window, the first in the list wins.
    rules :: ManageHook,
    -- | Keys, as in EZConfig: @[("M-M1-t", topicMenu)]@. The desktop's own are in keys/keys.toml, which also
    -- makes the list on M-S-/. These are for a part you add, and that list does not have them.
    binds :: [(String, X ())],
    -- | Modes, in which the keys mean something else for a while.
    modes :: [Mode]
  }

-- | A part that does nothing yet.
part :: String -> Part
part called = Part {name = called, starts = pure (), changed = pure (), happens = mempty, hears = [], rules = mempty, binds = [], modes = []}

-- | Adds the parts to the config, in the order of the list.
withParts :: [Part] -> XConfig l -> XConfig l
withParts parts conf =
  modal (concatMap modes parts) $
    conf
      { startupHook = startupHook conf <> mconcat [guarded (name p) () (starts p) | p <- parts],
        logHook = logHook conf <> mconcat [guarded (name p) () (changed p) | p <- parts],
        handleEventHook = handleEventHook conf <> mconcat [\e -> guarded (name p) (All True) (happens p e <> hear p e) | p <- parts],
        manageHook = manageHook conf <> mconcat [ask >>= liftX . guarded (name p) mempty . runQuery (rules p) | p <- parts]
      }
      `additionalKeysP` concatMap binds parts

hear :: Part -> Event -> X All
hear p e = All True <$ sequence_ [act ws | Just (what, ws) <- [clientMessage e], (what', act) <- hears p, what == what']

-- | Every message the parts listen to. MyCheck looks for duplicates.
heard :: [Part] -> [String]
heard = concatMap (map fst . hears)

-- | Runs an action. If it throws, that is logged, and the state is as before it.
guarded :: String -> a -> X a -> X a
guarded who instead act = do
  conf <- ask
  before <- get
  (a, after) <- io $ runX conf before act `E.catch` \e -> if leaves e then E.throwIO e else (instead, before) <$ failed who (E.displayException e)
  a <$ put after
  where
    -- xmonad is exiting, or another thread stops this action.
    leaves e
      | Just (_ :: ExitCode) <- E.fromException e = True
      | Just (_ :: E.SomeAsyncException) <- E.fromException e = True
      | otherwise = False

-- | Reports each failure once: the same one after every change would fill the disk.
failed :: String -> String -> IO ()
failed who why = do
  known <- readIORef failures
  let new = Set.notMember (who, why) known
      first = all ((/= who) . fst) known
  when new $ do
    writeIORef failures (Set.insert (who, why) known)
    at <- getZonedTime
    let line = takeWhile (/= '.') (show at) ++ " " ++ who ++ ": " ++ why
    hPutStrLn stderr line
    quietly $ do
      dir <- getXdgDirectory XdgState "xw"
      createDirectoryIfMissing True dir
      appendFile (dir ++ "/xmonad.log") (line ++ "\n")
  when first $ quietly (safeSpawn "notify-send" ["-a", "xmonad", "--", "Part of xmonad failed: " ++ who, "The rest goes on. " ++ takeWhile (/= '\n') why])
  where
    quietly act = act `E.catch` \e -> hPutStrLn stderr (show (e :: E.IOException))

{-# NOINLINE failures #-}
failures :: IORef (Set.Set (String, String))
failures = unsafePerformIO (newIORef Set.empty)
