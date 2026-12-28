-- | Web search and manual pages. The island asks for the words.
module Custom.MySearch (searchGroup, manual) where

import Control.Exception (IOException, try)
import Custom.MyAsk
import Custom.MyChords
import Custom.MyPrograms (inTerminal)
import Data.List (stripPrefix)
import Data.Maybe (fromMaybe)
import Data.Set qualified as Set
import System.Directory (listDirectory)
import XMonad
import XMonad.Actions.Search qualified as S
import XMonad.Util.Run (safeSpawn)

-- | M-s, the letter of a site, and then what to look for.
searchGroup :: X ()
searchGroup = chords "Search the web" Once [Chord key called (look called engine) | (key, called, engine) <- engines]
  where
    look called (S.SearchEngine _ site) =
      question
        Question
          { asks' = called,
            symbol = "search",
            hint = "What to look for",
            rows = [],
            fresh = "",
            written = Just (\_ text -> safeSpawn "watari" ["browser", site text]),
            help = [("Enter", "Look it up in the browser")]
          }

-- | The letter after M-s, what the island calls it, and the address the words are
-- added to.
engines :: [(String, String, S.SearchEngine)]
engines =
  [ ("a", "Arch wiki", S.searchEngine "archwiki" "https://wiki.archlinux.org/index.php?search="),
    ("g", "Google", S.google),
    ("h", "Hoogle", S.hoogle),
    ("i", "IMDb", S.imdb),
    ("p", "AUR", S.aur),
    ("s", "Stack Overflow", S.searchEngine "stackoverflow" "https://stackoverflow.com/search?q="),
    ("w", "Wikipedia", S.wikipedia),
    ("y", "YouTube", S.youtube)
  ]

-- | M-M1-m: the manual pages for programs (1), files (5), general topics (7) and
-- administration (8), in a terminal.
manual :: X ()
manual = do
  pages <- io (concat <$> mapM inIt ["1", "5", "7", "8"])
  question
    Question
      { asks' = "Manual page",
        symbol = "menu_book",
        hint = "The name of a program or a file",
        rows = [Row called (kind section) "" (const (open section called)) | (called, section) <- Set.toList (Set.fromList pages)],
        fresh = "As written",
        written = Just (\_ text -> open "" (filter (`notElem` "'\\") text)),
        help = [("Enter", "Read it")]
      }
  where
    open section called = spawn (inTerminal "desk.manual" ("man " ++ section ++ " '" ++ called ++ "'"))
    inIt section = do
      names <- either (\e -> const [] (e :: IOException)) id <$> try (listDirectory ("/usr/share/man/man" ++ section))
      pure [(name section n, section) | n <- names]
    name section file = reverse (fromMaybe (reverse file) (dropTo (reverse ('.' : section)) (reverse file)))
    -- "ls.1.gz" and "ls.1" are both the page "ls".
    dropTo _ "" = Nothing
    dropTo end s@(_ : more) = case stripPrefix end s of Just rest -> Just rest; Nothing -> dropTo end more
    kind section = case section of "1" -> "Program"; "5" -> "File"; "7" -> "About"; _ -> "For the administrator"
