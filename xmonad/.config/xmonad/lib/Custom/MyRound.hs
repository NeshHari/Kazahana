{-# LANGUAGE FlexibleContexts, FlexibleInstances, MultiParamTypeClasses #-}

-- | Choosing a layout: M-Space goes round the first few, and the island's picker
-- shows them all, each drawn with the windows that are open.
module Custom.MyRound (rounds, Rounds, layoutSaid, GoTo (..)) where

import Control.Monad (forM, forM_, when)
import Data.ByteString.Char8 qualified as B8
import Data.IORef
import Data.List (elemIndex, find)
import Data.Maybe (fromMaybe, isNothing)
import Data.Text qualified as T
import Data.Text.Encoding (decodeUtf8With)
import Data.Text.Encoding.Error (lenientDecode)
import XMonad
import XMonad.Layout.MultiToggle
import XMonad.Layout.MultiToggle.Instances
import XMonad.River.Wire (ObjectId (..))
import XMonad.StackSet qualified as W
import XMonad.Util.Invisible (Invisible (..))
import Custom.MyDesk (Json (..))
import Custom.MyIsland (tell)
import Custom.MyMax (MAXIMISE (..))

-- | How many of the layouts M-Space goes round, the layouts, and the workspace, area
-- and windows they were last given, to draw the others with.
data Rounds l a = Rounds Int (l a) (Invisible Maybe (WorkspaceId, Rectangle, Maybe (W.Stack a)))
  deriving (Show, Read)

-- | Wraps layouts that are joined with |||. M-Space goes round the first few, and
-- from any other to the first.
rounds :: Int -> l a -> Rounds l a
rounds often l = Rounds often l (I Nothing)

-- | Every layout by name, in their order. The type of ||| cannot be asked for them,
-- so this goes round once. Where a workspace has layouts of its own, these are they.
namesOf :: LayoutClass l Window => l Window -> X [String]
namesOf l = do
  start <- to FirstLayout l
  let go here = to NextLayout here >>= \next -> if description next == description start then pure [] else (description next :) <$> go next
  (description start :) <$> go start
  where
    to m x = fromMaybe x <$> handleMessage x (SomeMessage m)

-- | The picker's question: the layout in use, the area, and for each layout its name
-- and where it would put the windows.
newtype Ask = Ask (IORef (Maybe (String, Rectangle, [(String, [(Window, Rectangle)])])))

-- | Asks for the names alone. Under a maximised window nothing answers.
newtype Names = Names (IORef (Maybe [String]))

-- | Into deep focus (True) or out of it (False), when a layout is chosen.
newtype GoTo = GoTo Bool

instance Message Ask
instance Message Names
instance Message GoTo

instance LayoutClass l Window => LayoutClass (Rounds l) Window where
  description (Rounds _ l _) = description l

  runLayout (W.Workspace i (Rounds often l _) st) r = do
    (wrs, new) <- runLayout (W.Workspace i l st) r
    pure (wrs, Just (Rounds often (fromMaybe l new) (I (Just (i, r, st)))))

  handleMessage (Rounds often l given) m
    | Just NextLayout <- fromMessage m = do
        first <- take often <$> namesOf l
        inner (SomeMessage (JumpToLayout (after first (description l))))
    | Just (Names answer) <- fromMessage m = do
        namesOf l >>= io . writeIORef answer . Just
        pure Nothing
    | Just (Ask answer) <- fromMessage m = do
        case given of
          I (Just (i, r, st)) -> do
            -- On an empty workspace, draw three windows, and four in Grid, which with three looks like Tall.
            let drawn name = Just (fromMaybe (W.Stack (ObjectId 1) [] (map ObjectId ([2, 3] ++ [4 | name == "Grid"]))) st)
            called <- namesOf l
            each <- forM called $ \name -> do
              l' <- fromMaybe l <$> handleMessage l (SomeMessage (JumpToLayout name))
              (wrs, _) <- runLayout (W.Workspace i l' (drawn name)) r
              pure (name, wrs)
            io (writeIORef answer (Just (description l, r, each ++ [("Max", [(W.focus w, r) | Just w <- [drawn "Max"]])])))
          _ -> pure ()
        pure Nothing
    | otherwise = inner m
    where
      inner m' = fmap (\l' -> Rounds often l' given) <$> handleMessage l m'
      after first name = case elemIndex name first of
        Just n -> cycle first !! (n + 1)
        Nothing -> concat (take 1 first)

-- | Goes straight to a layout by name, leaving maximised, fullscreen or deep focus.
-- "Max", "Full" or "Focus", alone or after the name, goes back into that. One
-- refresh, so that every window moves only once.
chooseLayout :: [String] -> X ()
chooseLayout said = do
  (_, names) <- uncover
  let named ws = find ((== ws) . words) names
      (name, more) = break (`elem` covers) said
  case named said of
    Just whole -> tell' (JumpToLayout whole)
    Nothing -> do
      mapM_ (tell' . JumpToLayout) (named name)
      mapM_ over (take 1 more)
  refresh

-- | Leaves what lies over the layout. Returns that, and the names of all layouts here.
-- Under a maximised window there is no answer, and this is how it is known: a layout
-- somebody adds may be called Full as well.
uncover :: X (String, [String])
uncover = do
  whole <- first
  tell' (GoTo False)
  now <- first
  ref <- io (newIORef Nothing)
  tell' (Names ref)
  heard <- io (readIORef ref)
  when (isNothing heard) $ mapM_ over now >> tell' (Names ref)
  names <- fromMaybe [] <$> io (readIORef ref)
  pure (concat [w | w <- whole, w == "Focus" || isNothing heard], names)
  where
    first = gets (take 1 . words . description . W.layout . W.workspace . W.current . windowset)

-- | What can lie over a layout.
covers :: [String]
covers = ["Max", "Full", "Focus"]

-- | Into or out of what lies over a layout.
over :: String -> X ()
over "Max" = tell' (Toggle MAXIMISE)
over "Full" = tell' (Toggle NBFULL)
over "Focus" = tell' (GoTo True)
over _ = pure ()

tell' :: Message m => m -> X ()
tell' m = gets (W.workspace . W.current . windowset) >>= sendMessageWithNoRefresh m

-- | What the picker sends: "ask", or "go" and a layout. The words come as bytes, and
-- somebody's name for a layout may have more than ASCII in it.
layoutSaid :: [String] -> X ()
layoutSaid ["ask"] = tellIsland
layoutSaid ("go" : name) = chooseLayout (map (T.unpack . decodeUtf8With lenientDecode . B8.pack) name)
layoutSaid _ = pure ()

-- | Answers the picker in $XDG_RUNTIME_DIR/xmonad/_LAYOUTS: the size of the area, and
-- for each layout its tiles as [window, x, y, w, h], from the corner of that area.
tellIsland :: X ()
tellIsland = do
  -- The layout under a maximised window gets no messages, so leave that state for
  -- the question. Nothing is drawn in between.
  before <- gets windowset
  (whole, _) <- uncover
  ref <- io (newIORef Nothing)
  tell' (Ask ref)
  modify (\s -> s {windowset = before})
  said <- io (readIORef ref)
  forM_ said $ \(name, Rectangle x y w h, each) ->
    io . tell "_LAYOUTS" $
      Object
        [ ("now", Text name),
          ("over", Text whole),
          ("space", List [Whole (toInteger w), Whole (toInteger h)]),
          ("layouts", List [Object [("name", Text n), ("tiles", List [List (map Whole [number win, toInteger (a - x), toInteger (b - y), toInteger c, toInteger d]) | (win, Rectangle a b c d) <- wrs])] | (n, wrs) <- each])
        ]
  where
    number w = read ('0' : filter (`elem` ['0' .. '9']) (show w)) :: Integer
