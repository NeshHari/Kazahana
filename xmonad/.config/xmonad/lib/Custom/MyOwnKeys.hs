-- | Your own keys, as keys/build --own wrote them from ~/.config/keys/own.toml.
-- xmonad reads them when it starts, so M-q picks up new ones without compiling.
module Custom.MyOwnKeys (ownKeys) where

import Custom.MyIsland (island)
import System.Environment (getEnv)
import System.IO
import System.IO.Error (catchIOError)
import XMonad

-- | None if there is no such file.
ownKeys :: IO [(String, X ())]
ownKeys = do
  home <- getEnv "HOME"
  text <- wholeFile (home ++ "/.config/keys/xmonad") `catchIOError` const (pure "")
  pure [(key, act rest) | l <- lines text, (key, _ : more) <- [tab l], (kind, _ : rest) <- [tab more], Just act <- [lookup kind kinds]]
  where
    kinds = [("island", island), ("run", spawn)]
    tab = break (== '\t')
    wholeFile f = withFile f ReadMode $ \h -> hSetEncoding h utf8 >> hGetContents' h
