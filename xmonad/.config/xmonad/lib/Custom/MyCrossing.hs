{-# LANGUAGE LambdaCase #-}

-- | Crossing to another desktop and back. Watari asks xmonad for the state of
-- its windows, and later has it restored (watari/src/put.rs).
--
-- The answer is what M-q would save, one thing on each line, with tabs between
-- the fields:
--
-- > space  TAG  LAYOUT              a workspace, and its layout as M-q writes it
-- > float  WINDOW  X Y WIDTH HEIGHT its place, as fractions of the screen
-- > away   WINDOW                   put away, the latest first
-- > more   NAME  STATE              other saved state, see `kept`
--
-- What Watari sends back has these lines. All of it is applied in one step, so
-- that every window moves only once:
--
-- > space  TAG  full | -  WINDOWS  LAYOUT    in order, the focused one with a *
-- > pads   WINDOWS                           hidden scratchpads
-- > show   TAG  TAG ...                      the workspace on each screen
-- > use    SCREEN                            the one in use
-- > float, away, more                        as above
module Custom.MyCrossing (crossingPart, quiet, Wish (..), Stay (..), wish, arranged) where

import Control.Exception (IOException, try)
import Control.Monad (forM, unless)
import Custom.MyIsland (announce, shared)
import Custom.MyPart
import Data.Char (isAlphaNum, isAscii)
import Data.List (sortOn, (\\))
import Data.Map.Strict qualified as M
import Data.Maybe (fromMaybe, isJust, mapMaybe)
import Data.Ratio (denominator, numerator, (%))
import Data.Set qualified as Set
import Text.Read (readMaybe)
import XMonad
import XMonad.Actions.DynamicWorkspaces (addHiddenWorkspace)
import XMonad.Layout.MultiToggle (Toggle (..))
import XMonad.Layout.MultiToggle.Instances (StdTransformers (NBFULL))
import XMonad.River.Wire (ObjectId (..))
import XMonad.StackSet qualified as W
import XMonad.Util.ExtensibleState qualified as XS
import XMonad.Util.Minimize (Minimized (..))
import XMonad.Util.NamedScratchpad (scratchpadWorkspaceTag)

crossingPart :: Part
crossingPart = (part "crossing") {hears = [("_CROSSING_SAY", mapM_ say), ("_CROSSING_PUT", mapM_ (put' . filter (/= '/'))), ("_CROSSING_QUIET", XS.put . Quiet)]}

-- | While windows come back, those of these programs open without the keyboard, so
-- that you go on typing in the window you were in. Watari says which, and "-" once
-- all are there.
newtype Quiet = Quiet [String]

instance ExtensionClass Quiet where
  initialValue = Quiet []

-- | Whether this window is one of them. Watari writes each name as one word
-- (watari/src/put.rs, plain).
quiet :: Query Bool
quiet = do
  app <- map plain <$> className
  Quiet apps <- liftX XS.get
  pure (app `elem` apps)
  where
    plain c = if isAscii c && isAlphaNum c || c `elem` "-_" then c else '.'

-- | The extensible state that goes along: the window made a scratchpad, the
-- windows on every workspace, the names of workspaces and which windows were main before.
kept :: [String]
kept = ["Adopted", "Everywhere", "WorkspaceNames", "MasterHistory"]

-- | Writes the answer to $XDG_RUNTIME_DIR/xmonad/_CROSSING. It ends with the word
-- that came with the request, so that Watari can tell which request it answers.
say :: String -> X ()
say word = do
  set <- gets windowset
  Minimized rects away <- XS.get
  states <- gets extensibleState
  let floats = M.union (M.mapMaybe id rects) (W.floating set)
      spaces' = [["space", W.tag w, show (W.layout w)] | w <- W.workspaces set, W.tag w /= scratchpadWorkspaceTag]
      more = [["more", n, text] | n <- kept, Just it <- [M.lookup n states], Just text <- [written it]]
      written = \case
        Left text -> Just text
        Right (PersistentExtension s) -> Just (show s)
        _ -> Nothing
  io . announce "_CROSSING" . unlines . map (line . filter (not . null)) $
    spaces'
      ++ [["float", number w, unwords (map ratio [x, y, ww, h])] | (w, W.RationalRect x y ww h) <- M.toList floats]
      ++ [["away", number w] | w <- away]
      ++ more
      ++ [["said", word]]
  where
    line = foldr1 (\a b -> a ++ "\t" ++ b)
    number (ObjectId n) = show n
    ratio r = show (numerator r) ++ "/" ++ show (denominator r)

-- | The state to restore. A window is named by its number.
data Wish = Wish
  { stays :: [Stay],
    hidden :: [Window],
    floats' :: M.Map Window W.RationalRect,
    aways :: [Window],
    seenOn :: [WorkspaceId],
    uses :: Maybe Int,
    others :: [(String, String)]
  }
  deriving (Eq, Show)

data Stay = Stay {tagOf :: WorkspaceId, fills :: Bool, order :: [Window], ahead :: Maybe Window, how :: String}
  deriving (Eq, Show)

wish :: String -> Wish
wish text = Wish (mapMaybe stay said) (concat [mapMaybe window (words ws) | ["pads", ws] <- said]) places (concat [mapMaybe window [w] | ["away", w] <- said]) (concat [tags | "show" : tags <- said]) (one [readMaybe n | ["use", n] <- said]) [(n, s) | ["more", n, s] <- said]
  where
    said = map tabs (lines text)
    places = M.fromList [(w, r) | ["float", w', ps] <- said, Just w <- [window w'], Just r <- [rect (words ps)]]
    stay = \case
      ["space", tag, full, ws, layout] ->
        Just (Stay tag (full == "full") (mapMaybe (window . filter (/= '*')) (words ws)) (one [window (drop 1 w) | w@('*' : _) <- words ws]) layout)
      _ -> Nothing
    one = \case
      x : _ -> x
      [] -> Nothing
    window = fmap ObjectId . readMaybe
    rect ps = case mapMaybe ratio ps of
      [x, y, w, h] | w > 0, h > 0 -> Just (W.RationalRect x y w h)
      _ -> Nothing
    ratio s = case break (== '/') s of
      (a, '/' : b) | Just n <- readMaybe a, Just d <- readMaybe b, d /= 0 -> Just (n % d)
      _ -> Nothing
    tabs s = case break (== '\t') s of
      (a, _ : rest) -> a : tabs rest
      (a, []) -> [a]

-- | Puts the windows where they belong. Those that Watari does not name stay on
-- their workspace, behind the others; those that have closed are skipped.
arranged :: (Ord sid) => Wish -> W.StackSet WorkspaceId l Window sid sd -> W.StackSet WorkspaceId l Window sid sd
arranged w s = used (foldl shown placed (zip (map W.screen (sortOn W.screen (W.screens s))) (seenOn w)))
  where
    there = Set.fromList (W.allWindows s)
    listed = [(tagOf p, filter (`Set.member` there) (order p), ahead p) | p <- stays w, W.tagMember (tagOf p) s] ++ [(scratchpadWorkspaceTag, filter (`Set.member` there) (hidden w), Nothing) | W.tagMember scratchpadWorkspaceTag s]
    spoken = Set.fromList (concat [ws | (_, ws, _) <- listed])
    floating' = M.filterWithKey (\win _ -> win `Set.member` there && win `notElem` aways w) (floats' w)
    placed = (W.mapWorkspace lay s) {W.floating = M.union floating' (M.filterWithKey (\win _ -> win `Set.notMember` spoken) (W.floating s))}
    lay ws = ws {W.stack = stack (new ++ [x | x <- old, x `Set.notMember` spoken]) front}
      where
        old = W.integrate' (W.stack ws)
        (new, front) = case [(a, f) | (t, a, f) <- listed, t == W.tag ws] of
          (a, f) : _ -> (a, f : [W.focus <$> W.stack ws])
          [] -> ([], [W.focus <$> W.stack ws])
    stack [] _ = Nothing
    stack all' fronts = case [break (== f) all' | Just f <- fronts, f `elem` all'] of
      (up, f : down) : _ -> Just (W.Stack f (reverse up) down)
      _ -> W.differentiate all'
    shown set (sid, tag)
      | W.tagMember tag set, Just here <- W.lookupWorkspace sid set = W.greedyView tag (W.view here set)
      | otherwise = set
    used set = fromMaybe (keep set) $ do
      n <- uses w
      sid <- lookup n (zip [0 ..] (map W.screen (sortOn W.screen (W.screens set))))
      here <- W.lookupWorkspace sid set
      pure (W.view here set)
    keep set = maybe set (`W.view` set) (W.lookupWorkspace (W.screen (W.current s)) set)

-- | Restores the state in $XDG_RUNTIME_DIR/xmonad/_PUT, and then writes the word
-- that came with the request to _CROSSING.
put' :: String -> X ()
put' word = do
  text <- io (shared "_PUT" >>= \p -> try (readFile p >>= \t -> length t `seq` pure t))
  case text of
    Left e -> trace (show (e :: IOException))
    Right t -> bring (wish t)
  io (announce "_CROSSING" ("said\t" ++ word))

bring :: Wish -> X ()
bring w = do
  tags <- gets (map W.tag . W.workspaces . windowset)
  mapM_ addHiddenWorkspace ((map tagOf (filter (not . null . order) (stays w)) ++ seenOn w ++ [scratchpadWorkspaceTag | not (null (hidden w))]) \\ tags)
  usual <- asks (layoutHook . config)
  now <- gets (M.fromList . map (\ws -> (W.tag ws, W.layout ws)) . W.workspaces . windowset)
  layouts <- forM (stays w) $ \p -> do
    let old = case readsLayout usual (how p) of
          [(l, "")] | not (null (how p)) -> l
          _ -> fromMaybe usual (M.lookup (tagOf p) now)
        full = take 1 (words (description old)) == ["Full"]
    new <- if full == fills p then pure Nothing else handleMessage old (SomeMessage (Toggle NBFULL))
    pure (tagOf p, fromMaybe old new)
  XS.modify $ \(Minimized rects away) ->
    let spoken = Set.fromList (concatMap order (stays w) ++ hidden w)
        rest = filter (`Set.notMember` spoken) away
     in Minimized (M.union (M.fromList [(a, M.lookup a (floats' w)) | a <- aways w]) (M.restrictKeys rects (Set.fromList rest))) (aways w ++ rest)
  unless (null (others w)) $
    modify $ \st -> st {extensibleState = M.union (M.fromList [(n, Left s) | (n, s) <- others w, n `elem` kept]) (extensibleState st)}
  let own = M.fromList layouts
  windows $ W.mapWorkspace (\ws -> if isJust (M.lookup (W.tag ws) own) then ws {W.layout = own M.! W.tag ws} else ws) . arranged w
