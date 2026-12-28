{-# LANGUAGE FlexibleInstances, MultiParamTypeClasses #-}

-- | Deep focus: only the focused window, in the middle of the screen, at the size
-- in ~/.local/state/xw/focus (80% unless `watari focus size` has changed it). The
-- island hides its strip and makes the wallpaper behind the window soft and
-- grainy.
--
-- M-C-f, or M-C and a click on a window, turns it on and off. M-C-= and M-C--, or
-- M-C and the wheel, make the window bigger and smaller. M-j and M-k put another
-- window in its place.
module Custom.MyFocus
  ( deep,
    Deep,
    DeepFocus (..),
    focusPart,
  )
where

import Control.Exception (IOException)
import Control.Exception qualified as E
import Custom.MyPart
import Custom.MyRound (GoTo (..), layoutSaid)
import System.Directory (getHomeDirectory)
import System.Environment (lookupEnv)
import System.FilePath ((</>))
import XMonad
import XMonad.Layout.LayoutModifier
import Text.Read (readMaybe)
import XMonad.Prelude (fromMaybe)
import XMonad.StackSet qualified as W

-- | On or off, and the share of the screen the window gets.
data Deep a = Deep Bool Rational deriving (Read, Show)

data DeepFocus = DeepToggle | DeepIn | DeepOut | DeepSize Rational

instance Message DeepFocus

deep :: l Window -> ModifiedLayout Deep l Window
deep = ModifiedLayout (Deep False 0.8)

instance LayoutModifier Deep Window where
  modifyLayout (Deep True size) ws r
    | Just st <- W.stack ws = pure ([(W.focus st, middle size r)], Nothing)
  modifyLayout _ ws r = runLayout ws r

  handleMess (Deep on size) m
   | Just (GoTo in') <- fromMessage m = if in' == on then pure Nothing else if on then out else forward
   | otherwise = case fromMessage m of
    Just DeepToggle -> if on then out else forward
    Just DeepIn -> if on then pure Nothing else forward
    Just DeepOut -> if on then out else pure Nothing
    Just (DeepSize s) | s /= size -> pure (Just (Deep on s))
    _ -> pure Nothing
    where
      forward = Just . Deep True <$> io focusSize
      out = pure (Just (Deep False size))

  -- "Focus 80": the island reads this and hides its strip.
  modifyDescription (Deep True size) _ = "Focus " ++ show (round (size * 100) :: Int)
  modifyDescription _ l = description l

middle :: Rational -> Rectangle -> Rectangle
middle size (Rectangle x y w h) = Rectangle (x + fromIntegral ((w - w') `div` 2)) (y + fromIntegral ((h - h') `div` 2)) w' h'
  where
    w' = round (fromIntegral w * size)
    h' = round (fromIntegral h * size)

-- | The size Watari keeps, from 0.4 to 1.
focusSize :: IO Rational
focusSize = do
  home <- getHomeDirectory
  dir <- fromMaybe (home </> ".local/state") <$> lookupEnv "XDG_STATE_HOME"
  text <- either (const "") id <$> try (strictly (dir </> "xw" </> "focus"))
  let said = [n | ["size", v] <- map words (lines text), Just n <- [readMaybe v :: Maybe Int]]
  pure (max 0.4 (min 1 (fromIntegral (last (80 : said)) / 100)))
  where
    strictly :: FilePath -> IO String
    strictly path = readFile path >>= \t -> length t `seq` pure t
    try :: IO a -> IO (Either IOException a)
    try = E.try

-- | _XW_FOCUS comes from `watari focus`, with "again" for a new size, and
-- _ISLAND_LAYOUT from the island's layout picker.
focusPart :: Part
focusPart =
  (part "deep focus and layouts")
    { hears =
        [ ("_XW_FOCUS", \said -> case said of
              ["toggle"] -> sendMessage DeepToggle
              ["in"] -> sendMessage DeepIn
              ["out"] -> sendMessage DeepOut
              ["again"] -> io focusSize >>= sendMessage . DeepSize
              _ -> pure ()),
          ("_ISLAND_LAYOUT", layoutSaid)
        ]
    }
