-- | What the island knows of the desktop, as one line of JSON in
-- $XDG_RUNTIME_DIR/xmonad/_DESK. docs/XMONAD.md explains every field, and
-- test/Unit.hs tests them. This module is pure: Custom.MyIsland collects the
-- values.
module Custom.MyDesk (Desk (..), Screen' (..), Space (..), Win (..), Json (..), deskVersion, desk, nextFront, render) where

import Data.Char (ord)
import Data.List (intercalate)
import Numeric (showFFloat, showHex)
import XMonad (Rectangle (..))

-- | Goes up when a field changes its meaning or is removed, not for a new field.
deskVersion :: Int
deskVersion = 1

data Desk = Desk
  { -- | When this xmonad started, in milliseconds.
    since :: Integer,
    screens' :: [Screen'],
    -- | The one in use, counted from 0.
    inUse :: Int,
    -- | The layout of the workspace in use.
    layoutNow :: String,
    -- | The mode the keys are in, if any.
    modeNow :: Maybe String,
    spaces :: [Space],
    -- | Hidden scratchpads.
    waiting :: [Win],
    -- | How many programs have come to the front so far, and the last eight, the current one at
    -- the end. A late reader still learns of a window that was there only for a moment.
    fronts' :: (Integer, [String])
  }

data Screen' = Screen' {area :: Rectangle, shows' :: Int}

data Space = Space
  { tag' :: String,
    -- | Another name to show, if it has one.
    label' :: Maybe String,
    layoutOf :: String,
    -- | The layout's numbers, such as how many main windows: see Custom.MyNumbers.
    numbersOf :: [(String, Double)],
    wins :: [Win]
  }

data Win = Win
  { ident :: String,
    app :: String,
    called :: String,
    process :: Maybe Integer,
    -- | The compositor's identifier for it, needed to take its picture.
    shot :: Maybe String,
    -- | Where it is, or was when it was last visible.
    place :: Maybe Rectangle,
    -- | What is true of it: focus, front, urgent, min, float.
    marks :: [String]
  }

-- | Adds the program in front, unless it is the last one already.
nextFront :: Desk -> (Integer, [String]) -> (Integer, [String])
nextFront d (n, apps)
  | n > 0 && last apps == now = (n, apps)
  | otherwise = (n + 1, drop (length apps - 7) apps ++ [now])
  where
    now = case [app w | s <- spaces d, w <- wins s, "focus" `elem` marks w] of
      a : _ -> a
      [] -> ""

data Json = Text String | Whole Integer | Number Double | Flag Bool | List [Json] | Object [(String, Json)]

desk :: Desk -> Json
desk d =
  Object $
    [ ("v", int deskVersion),
      ("since", Whole (since d)),
      ("screens", List [Object (shape (area s) ++ [("ws", int (shows' s))]) | s <- screens' d]),
      ("focus", int (inUse d)),
      ("layout", Text (layoutNow d))
    ]
      ++ [("mode", Text m) | Just m <- [modeNow d]]
      ++ [("ws", List (map space (spaces d))), ("pads", List (map win (waiting d)))]
      ++ [("fronts", Object [("n", Whole (fst (fronts' d))), ("apps", List (map Text (snd (fronts' d))))])]
  where
    space s =
      Object $
        [("name", Text (tag' s))]
          ++ [("label", Text l) | Just l <- [label' s]]
          ++ [("layout", Text (layoutOf s))]
          ++ [("numbers", Object [(k, Number n) | (k, n) <- numbersOf s]) | not (null (numbersOf s))]
          ++ [("wins", List (map win (wins s)))]
    win w =
      Object $
        [("id", Text (ident w)), ("app", Text (app w)), ("title", Text (called w))]
          ++ [("pid", Whole p) | Just p <- [process w]]
          ++ [("shot", Text n) | Just n <- [shot w]]
          ++ maybe [] shape (place w)
          ++ [(m, Flag True) | m <- marks w]
    shape (Rectangle x y w h) = [("x", int x), ("y", int y), ("w", int w), ("h", int h)]
    int :: (Integral a) => a -> Json
    int = Whole . toInteger

render :: Json -> String
render j = case j of
  Text s -> string s
  Whole n -> show n
  Number n -> showFFloat (Just 3) n ""
  Flag b -> if b then "true" else "false"
  List xs -> "[" ++ intercalate "," (map render xs) ++ "]"
  Object fields -> "{" ++ intercalate "," [string k ++ ":" ++ render v | (k, v) <- fields] ++ "}"
  where
    string s = "\"" ++ concatMap escape s ++ "\""
    escape c
      | c `elem` "\"\\" = ['\\', c]
      | c < ' ' = "\\u" ++ replicate (4 - length (hex c)) '0' ++ hex c
      | otherwise = [c]
    hex c = showHex (ord c) ""
