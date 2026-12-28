-- | Workspaces. The first five are always there. You make others by naming them, and
-- they go away when they are hidden and empty. A workspace with a folder and
-- programs is a project: it stays in the list for the next session, and starts its
-- programs if it is empty when you go there.
module Custom.MyWorkspaces
  ( myWorkspaces,
    WSNumber,
    toWorkspace,
    takeTo,
    placeMenu,
    placeGroup,
    goPlace,
    takePlace,
    swapWith,
    freeWorkspace,
    toFreeWorkspace,
    workspacesPart,
  )
where

import Control.Exception (IOException, try)
import Control.Monad (filterM, unless, void, when)
import Custom.MyAsk
import Custom.MyChords
import Custom.MyPart
import Custom.MyTerminal (isTerminal)
import Data.Char (isSpace, toUpper)
import Data.List (dropWhileEnd, intercalate, isPrefixOf, nub, sortOn, stripPrefix, (\\))
import Data.Map.Strict qualified as M
import Data.Maybe (catMaybes, fromMaybe, isNothing)
import System.Directory
import System.FilePath (takeDirectory, takeFileName, (</>))
import System.IO (IOMode (ReadMode), hGetContents, withFile)
import Text.Read (readMaybe)
import XMonad
import XMonad.Actions.CycleWS (Direction1D (..), WSType (..), doTo, emptyWS, ignoringWSs, moveTo)
import XMonad.Actions.DynamicWorkspaces (addHiddenWorkspace, removeEmptyWorkspaceByTag)
import XMonad.Actions.SwapWorkspaces (swapWithCurrent)
import XMonad.Hooks.ManageHelpers (pid)
import XMonad.StackSet qualified as W
import XMonad.Util.ExtensibleState qualified as XS
import XMonad.Util.NamedScratchpad (scratchpadWorkspaceTag)
import XMonad.Util.WorkspaceCompare (getSortByIndex)

-- | The ones that are always there, in the order of their keys: M-1 is the first. There
-- can be more or fewer than five, with any names but "NSP", which has the hidden
-- scratchpads.
myWorkspaces :: [String]
myWorkspaces = ["one", "two", "three", "four", "five"]

type WSNumber = Int

-- | In the order the island shows them, without the one that holds hidden scratchpads.
inOrder :: X [String]
inOrder = do
  sorted <- getSortByIndex
  gets (filter (/= scratchpadWorkspaceTag) . map W.tag . sorted . W.workspaces . windowset)

-- | M-1 to M-9: the first five are always there, and from six on come those you
-- named, in their order.
toWorkspace, takeTo :: WSNumber -> X ()
toWorkspace n = numbered n (windows . W.greedyView)
takeTo n = numbered n (windows . W.shift)

numbered :: WSNumber -> (WorkspaceId -> X ()) -> X ()
numbered n act = inOrder >>= mapM_ act . take 1 . drop (n - 1)

-- | An empty workspace, for M-0 and M-S-0. The one that holds hidden scratchpads does
-- not count.
free :: WSType
free = emptyWS :&: ignoringWSs [scratchpadWorkspaceTag]

freeWorkspace, toFreeWorkspace :: X ()
freeWorkspace = do
  here <- gets (W.stack . W.workspace . W.current . windowset)
  if null here then pure () else moveTo Next free
toFreeWorkspace = doTo Next free getSortByIndex (\ws -> windows (W.view ws . W.shift ws))

-- | Each project by its name: its folder and the commands that start its programs.
-- Saved in ~/.local/state/xw/projects.
newtype Projects = Projects (M.Map String (FilePath, [String]))

instance ExtensionClass Projects where
  initialValue = Projects M.empty

-- | The workspace whose folder is xmonad's working directory, so that programs start
-- there.
newtype StandsIn = StandsIn String

instance ExtensionClass StandsIn where
  initialValue = StandsIn ""

keep :: (M.Map String (FilePath, [String]) -> M.Map String (FilePath, [String])) -> X ()
keep f = do
  Projects old <- XS.get
  let new = f old
  when (new /= old) $ do
    XS.put (Projects new)
    XS.put (StandsIn "")
    io $ do
      path <- fileOf
      createDirectoryIfMissing True (takeDirectory path)
      writeFile (path ++ ".new") (show new)
      renameFile (path ++ ".new") path

fileOf :: IO FilePath
fileOf = getXdgDirectory XdgState "xw/projects"

-- | Goes to a workspace by its name, and makes it if there is none.
goPlace, takePlace :: String -> X ()
goPlace said = unless (null (tidy said)) $ do
  let to = tidy said
  addHiddenWorkspace to
  windows (W.greedyView to)
  empty <- gets (null . W.stack . W.workspace . W.current . windowset)
  Projects known <- XS.get
  case M.lookup to known of
    Just (folder, starts') | empty -> stand to >> mapM_ (\s -> spawn ("cd " ++ quoted folder ++ " && " ++ s)) starts'
    _ -> pure ()
-- The same, with the focused window.
takePlace said = unless (null (tidy said)) $ do
  addHiddenWorkspace (tidy said)
  windows (\s -> W.greedyView (tidy said) (W.shift (tidy said) s))

tidy :: String -> String
tidy = dropWhileEnd isSpace . dropWhile isSpace

-- | M-C-p: every workspace and project by name. A name that is not in the list makes
-- a new workspace.
placeMenu :: X ()
placeMenu = do
  here <- gets (W.currentTag . windowset)
  open <- inOrder
  Projects known <- XS.get
  home <- io getHomeDirectory
  counted <- mapM on open
  let line (tag, names) = Row (nice tag) (if tag == here then "You are here" else names) "" (go tag)
      go tag shift' = if shift' then takePlace tag else goPlace tag
  question
    Question
      { asks' = "Go to a workspace",
        symbol = "space_dashboard",
        hint = "Its name, or a new one",
        rows =
          map line (zip open counted)
            ++ [Row tag (shortly home folder) "folder" (go tag) | (tag, (folder, _)) <- M.toList known, tag `notElem` open],
        fresh = "A new workspace",
        written = Just (\shift' text -> go (known' open text) shift'),
        help = [("Enter", "Go there"), ("Shift Enter", "Take this window along")]
      }
  where
    on tag = do
      ws <- gets (filter ((== tag) . W.tag) . W.workspaces . windowset)
      names <- mapM (runQuery className) (concatMap (W.integrate' . W.stack) ws)
      pure (if null names then "Empty" else intercalate ", " (nub (map appName' names)))
    -- "One" also finds "one".
    known' open text = fromMaybe text (lookup (map toUpper (tidy text)) [(map toUpper o, o) | o <- open])

nice :: String -> String
nice (c : cs) = toUpper c : cs
nice "" = ""

appName' :: String -> String
appName' app = nice (reverse (takeWhile (/= '.') (reverse app)))

-- | "~/kazahana" for a folder in the home, and the last two names of any other.
shortly :: FilePath -> FilePath -> String
shortly home folder | inHome@('~' : '/' : _) <- tilde home folder = inHome
shortly _ folder = case reverse (splitOn '/' folder) of
  b : a : _ : _ | not (null a) -> a </> b
  _ -> folder

tilde :: FilePath -> FilePath -> FilePath
tilde home f = maybe f ('~' :) (stripPrefix home f)

splitOn :: Char -> String -> [String]
splitOn c s = case break (== c) s of
  (a, _ : more) -> a : splitOn c more
  (a, []) -> [a]

-- | M-C-o, then a key for what to do with this workspace.
placeGroup :: X ()
placeGroup =
  chords "This workspace" Once $
    [ Chord "n" "Give it a name" naming,
      Chord "f" "Its folder: programs start there" folderMenu,
      Chord "k" "Keep it, with its programs" keepPrograms,
      Chord "x" "Forget the project" (gets (W.currentTag . windowset) >>= \here -> keep (M.delete here))
    ]
      ++ [Chord (show n) (if n == 1 then "Swap places with that workspace, 1 to 9" else "") (swapWith n) | n <- [1 .. 9]]

swapWith :: WSNumber -> X ()
swapWith n = numbered n (windows . swapWithCurrent)

-- | The first five keep their names, because M-1 to M-5 use them: naming one moves
-- its windows to a new workspace. Any other is renamed.
naming :: X ()
naming = do
  here <- gets (W.currentTag . windowset)
  question
    Question
      { asks' = "Name for this workspace",
        symbol = "edit",
        hint = if here `elem` myWorkspaces then "What its windows are for" else here,
        rows = [],
        fresh = "",
        written = Just (\_ text -> unless (null (tidy text)) (rename here (tidy text))),
        help = [("Enter", "Name it")]
      }
  where
    rename here new = do
      taken <- gets (W.tagMember new . windowset)
      unless taken $
        if here `elem` myWorkspaces
          then do
            addHiddenWorkspace new
            windows $ \s -> W.greedyView new (foldr (W.shiftWin new) s (W.index s))
          else do
            windows (W.renameTag here new)
            keep (\m -> maybe m (\p -> M.insert new p (M.delete here m)) (M.lookup here m))

-- | Chooses from the folders where projects usually are, or takes a path you type.
folderMenu :: X ()
folderMenu = do
  here <- gets (W.currentTag . windowset)
  home <- io getHomeDirectory
  found <- io (foldersIn home)
  let set folder = do
        path <- io (pathOf home folder)
        there <- io (doesDirectoryExist path)
        if there then keep (M.insertWith (\_ (_, ps) -> (path, ps)) here (path, [])) >> stand here else folderMenu
  question
    Question
      { asks' = "Folder for " ++ nice here,
        symbol = "folder",
        hint = "Look for one, or write its path",
        rows = [Row (takeFileName f) (takeDirectory (tilde home f)) "folder" (const (set f)) | f <- found],
        fresh = "This path",
        written = Just (const set),
        help = [("Enter", "Programs start there from now on")]
      }
  where
    pathOf home f = pure (case tidy f of '~' : more -> home ++ more; '/' : more -> '/' : more; other -> home </> other)

foldersIn :: FilePath -> IO [FilePath]
foldersIn home = do
  tops <- there [home </> d | d <- ["Projects", "projects", "code", "Code", "src", "dev", "Documents", "repos", "git"]]
  inside <- concat <$> mapM inIt tops
  own <- inIt home
  pure (nub (inside ++ own))
  where
    there = filterM doesDirectoryExist
    inIt d = do
      names <- either (\e -> const [] (e :: IOException)) id <$> try (listDirectory d)
      sortOn (map toUpper) <$> there [d </> n | n <- names, not ("." `isPrefixOf` n)]

-- | Saves the programs open on this workspace, with the commands that started them.
keepPrograms :: X ()
keepPrograms = do
  here <- gets (W.currentTag . windowset)
  wins <- gets (W.index . windowset)
  (terminals, others) <- partitionM (runQuery isTerminal) wins
  ids <- nub . catMaybes <$> mapM (runQuery pid) others
  home <- io getHomeDirectory
  lines' <- io (catMaybes <$> mapM started ids)
  -- All plain terminals are one process, so start one for each window instead.
  keep (M.alter (\was -> Just (maybe home fst was, map (const "~/scripts/terminal.sh") terminals ++ nub lines')) here)
  where
    partitionM which xs = do
      sorted <- mapM (\x -> (,) x <$> which x) xs
      pure ([x | (x, True) <- sorted], [x | (x, False) <- sorted])
    started p = do
      text <- try (withFile ("/proc" </> show p </> "cmdline") ReadMode (\h -> hGetContents h >>= \t -> length t `seq` pure t))
      pure $ case text of
        Right t | ws@(_ : _) <- filter (not . null) (splitOn '\0' t) -> Just (unwords (map quoted ws))
        Left e -> const Nothing (e :: IOException)
        _ -> Nothing

quoted :: String -> String
quoted s = "'" ++ concatMap (\c -> if c == '\'' then "'\\''" else [c]) s ++ "'"

-- | Makes the folder of this workspace, or else home, xmonad's working directory.
stand :: String -> X ()
stand tag = do
  Projects known <- XS.get
  XS.put (StandsIn tag)
  io $ do
    home <- getHomeDirectory
    let folder = maybe home fst (M.lookup tag known)
    void (try (setCurrentDirectory folder) :: IO (Either IOException ()))

workspacesPart :: Part
workspacesPart =
  (part "workspaces")
    { starts = do
        text <- io (fileOf >>= \p -> try (readFile p >>= \t -> length t `seq` pure t))
        case readMaybe =<< either (\e -> const Nothing (e :: IOException)) Just text of
          Just known -> XS.put (Projects known)
          Nothing -> pure (),
      changed = do
        here <- gets (W.currentTag . windowset)
        StandsIn there <- XS.get
        when (here /= there) (stand here)
        -- Remove the workspaces you named that are hidden and empty.
        over <- gets (\s -> [W.tag w | w <- W.hidden (windowset s), isNothing (W.stack w)] \\ (scratchpadWorkspaceTag : myWorkspaces))
        mapM_ removeEmptyWorkspaceByTag over
    }
