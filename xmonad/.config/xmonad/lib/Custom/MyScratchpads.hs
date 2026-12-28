-- | Scratchpads: a terminal, notes, files and more that a key shows over the other
-- windows and hides again, still running. They come down from the island's edge
-- and keep the size and place you gave them.
module Custom.MyScratchpads (padGroup, pad, padNames, adopt, adopted, isPad, padsPart, allPads) where

import Control.Exception (IOException, try)
import Control.Monad (filterM, forM_, unless, when)
import Custom.MyChords
import Custom.MyDesktops (liveDesktops)
import Custom.MyEverywhere (identifierOf)
import Custom.MyIsland (island, orIsland)
import Custom.MyPart
import Custom.MyPlaces (insetPart)
import Data.Map.Strict qualified as M
import Data.Maybe (isNothing, listToMaybe)
import System.Directory (XdgDirectory (XdgState), createDirectoryIfMissing, getXdgDirectory, renameFile)
import System.FilePath (takeDirectory)
import Text.Read (readMaybe)
import XMonad
import XMonad.Actions.DynamicWorkspaces (addHiddenWorkspace)
import XMonad.StackSet qualified as W
import XMonad.Util.ExtensibleState qualified as XS
import XMonad.Util.NamedScratchpad

-- | For a scratchpad of your own a line here is enough: its key after M-C-s, its name,
-- the description, the app id of its window, the command, and the share of the
-- screen it gets the first time. After that it comes back at the size you gave it,
-- which ~/.local/state/xw/pads remembers: delete that to begin again.
pads :: [(String, String, String, String, String, (Rational, Rational))]
pads =
  [ ("t", "quick commands", "Terminal", "quick.commands", term "quick.commands", (3 / 5, 1 / 2)),
    ("n", "utakata", "Notes, in Utakata", "utakata", "exec utakata show", (2 / 5, 3 / 5)),
    ("f", "files", "Files", "desk.files", term "desk.files" ++ " -e yazi", (2 / 3, 3 / 4)),
    ("m", "monitor", "What the machine is doing", "desk.monitor", term "desk.monitor" ++ " -e btop", (3 / 4, 4 / 5)),
    ("c", "sums", "Calculator", "desk.sums", term "desk.sums" ++ " -e nu", (2 / 5, 2 / 5))
  ]
  where
    term called = "exec ~/scripts/terminal.sh --gtk-single-instance=false --class=" ++ called

-- | className is the app id here: a Wayland window has that one name, not two as on
-- X11. "wlrctl toplevel list" shows it.
allPads :: [NamedScratchpad]
allPads = [NS called start (className =? app) (lastPlace called size) | (_, called, _, app, start, size) <- pads] ++ liveDesktops

-- | The window of a music player.
player :: Query Bool
player = (`elem` ["spotify", "Spotify", "com.spotify.Client", "tidal-hifi", "YouTube Music", "org.gnome.Rhythmbox3", "io.bassi.Amberol"]) <$> className

padNames :: [String]
padNames = [called | (_, called, _, _, _, _) <- pads]

-- | Files, the monitor and sums open in the island if yazi, btop or nu is not
-- installed.
pad :: String -> X ()
pad called = case called of
  "files" -> orIsland "yazi" "files" comes
  "monitor" -> orIsland "btop" "monitor" comes
  "sums" -> orIsland "nu" "convert" comes
  _ -> comes
  where
    comes = namedScratchpadAction allPads called

isPad :: Query Bool
isPad = (`elem` [app | (_, _, _, app, _, _) <- pads]) <$> className

-- | M-C-s, then the letter of a scratchpad.
padGroup :: X ()
padGroup =
  chords "Scratchpads" Once $
    [Chord key says (pad called) | (key, called, says, _, _, _) <- pads]
      ++ [ Chord "p" "Music player" music,
           Chord "s" "Make this window one, or a plain one again" (withFocused adopt),
           Chord "<Space>" "The window you made a scratchpad" adopted
         ]

-- | The player's window if one is open, or else the island's music panel.
music :: X ()
music = do
  found <- gets (W.allWindows . windowset) >>= filterM (runQuery player)
  maybe (island "music") comeAndGo (listToMaybe found)

comeAndGo :: Window -> X ()
comeAndGo w = do
  here <- gets (elem w . W.index . windowset)
  if here then putAway w else bringHere w

putAway :: Window -> X ()
putAway w = do
  addHiddenWorkspace scratchpadWorkspaceTag
  windows (W.shiftWin scratchpadWorkspaceTag w)

bringHere :: Window -> X ()
bringHere w = do
  floats <- gets (M.lookup w . W.floating . windowset)
  place <- maybe (insetPart (2 / 3) (3 / 4)) pure floats
  windows $ \s -> W.focusWindow w (W.float w place (W.shiftWin (W.currentTag s) w s))

-- | The window you made a scratchpad, by the identifier the compositor gives it, which
-- survives M-q.
newtype Adopted = Adopted (Maybe String) deriving (Read, Show)

instance ExtensionClass Adopted where
  initialValue = Adopted Nothing
  extensionType = PersistentExtension

adoptedWindow :: X (Maybe Window)
adoptedWindow = do
  Adopted one <- XS.get
  case one of
    Nothing -> pure Nothing
    Just n -> gets (W.allWindows . windowset) >>= fmap listToMaybe . filterM (fmap (== Just n) . identifierOf)

-- | Makes this window a scratchpad that M-C-s Space shows and hides, or a tile
-- again if it is one already. There is only one: the window that was it before
-- goes back into the tiles.
adopt :: Window -> X ()
adopt w = do
  before <- adoptedWindow
  name' <- identifierOf w
  forM_ before $ \old -> windows $ \s -> W.sink old (if maybe True (`notElem` map (W.tag . W.workspace) (W.screens s)) (W.findTag old s) then W.shiftWin (W.currentTag s) old s else s)
  if before == Just w
    then XS.put (Adopted Nothing)
    else do
      XS.put (Adopted name')
      place <- insetPart (2 / 3) (3 / 4)
      windows (W.float w place)
      putAway w

adopted :: X ()
adopted = adoptedWindow >>= mapM_ comeAndGo

-- | The last place of each, in fractions of the screen. It is saved in
-- ~/.local/state/xw/pads for the next session. (xmonad stores extensible state by
-- the bare name of its type, so no two modules may use the same name.)
newtype PadPlaces = PadPlaces (M.Map String [Rational])

instance ExtensionClass PadPlaces where
  initialValue = PadPlaces M.empty

lastPlace :: String -> (Rational, Rational) -> ManageHook
lastPlace called (w, h) = do
  PadPlaces known <- liftX XS.get
  r <- case M.lookup called known of
    Just [x, y, w', h'] -> pure (W.RationalRect x y w' h')
    _ -> liftX (insetPart w h)
  customFloating r

padsPart :: Part
padsPart =
  (part "scratchpads")
    { starts = do
        addExclusives [padNames]
        text <- io (fileOf >>= try . strictly)
        case readMaybe =<< either (\e -> const Nothing (e :: IOException)) Just text of
          Just known -> XS.put (PadPlaces known)
          Nothing -> pure (),
      changed = remember,
      rules = namedScratchpadManageHook allPads
    }
  where
    strictly path = readFile path >>= \t -> length t `seq` pure t

fileOf :: IO FilePath
fileOf = getXdgDirectory XdgState "xw/pads"

remember :: X ()
remember = do
  still <- gets (isNothing . dragging)
  when still $ do
    set <- gets windowset
    PadPlaces known <- XS.get
    let floats = [(w, r) | w <- W.index set, Just r <- [M.lookup w (W.floating set)]]
    unless (null floats) $ do
      now <- concat <$> mapM (\(w, W.RationalRect x y ww h) -> (\app -> [(called, [x, y, ww, h]) | (_, called, _, app', _, _) <- pads, app' == app]) <$> runQuery className w) floats
      let new = M.union (M.fromList now) known
      when (new /= known) $ do
        XS.put (PadPlaces new)
        io $ do
          path <- fileOf
          createDirectoryIfMissing True (takeDirectory path)
          writeFile (path ++ ".new") (show new)
          renameFile (path ++ ".new") path
