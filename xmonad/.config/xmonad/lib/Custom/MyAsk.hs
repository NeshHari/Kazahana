-- | A question in the island: a field to write in, a list to choose from, or
-- both. XMonad.Prompt would open its own window, in its own style. xmonad does
-- not wait for the answer: it comes back as a message.
--
-- > question (choose "Go to" [row "Mail" "two windows" (const showMail)])
module Custom.MyAsk (Question (..), Row (..), row, choose, question, askPart) where

import Custom.MyIsland (island, tell)
import Custom.MyPart
import Custom.MyDesk (Json (..))
import Data.Maybe (isJust, listToMaybe)
import Text.Read (readMaybe)
import XMonad
import XMonad.Util.ExtensibleState qualified as XS

-- | Whether Shift was held for the answer.
type Shifted = Bool

data Question = Question
  { asks' :: String,
    symbol :: String,
    -- | Shown in the empty field.
    hint :: String,
    rows :: [Row],
    -- | Shown beside typed words that match no row.
    fresh :: String,
    -- | What to do with such words. Without it only the rows can be chosen.
    written :: Maybe (Shifted -> String -> X ()),
    -- | Keys and what they do, for the line at the bottom.
    help :: [(String, String)]
  }

data Row = Row {says :: String, about :: String, sign :: String, then' :: Shifted -> X ()}

row :: String -> String -> String -> X () -> Row
row what more icon act = Row what more icon (const act)

choose :: String -> String -> [Row] -> Question
choose what icon rs = Question {asks' = what, symbol = icon, hint = "Look for one", rows = rs, fresh = "", written = Nothing, help = [("Enter", "Choose")]}

-- | The open question and its number. A new one replaces it, and an answer to
-- an older one is ignored.
data Open = Open Int (Maybe Question)

instance ExtensionClass Open where
  initialValue = Open 0 Nothing

question :: Question -> X ()
question q = do
  Open n _ <- XS.get
  XS.put (Open (n + 1) (Just q))
  io . tell "_ASK" $
    Object
      [ ("id", Whole (toInteger (n + 1))),
        ("title", Text (asks' q)),
        ("symbol", Text (symbol q)),
        ("hint", Text (hint q)),
        ("fresh", Text (fresh q)),
        ("free", Flag (isJust (written q))),
        ("rows", List [Object [("name", Text (says r)), ("about", Text (about r)), ("symbol", Text (sign r))] | r <- rows q]),
        ("help", List [List [Text k, Text v] | (k, v) <- help q])
      ]
  island "choose"

-- | _ASKED 3 row 0 2: the third one, without Shift. _ASKED 3 words 1 some words.
askPart :: Part
askPart = (part "questions") {hears = [("_ASKED", answer)]}
  where
    answer (number : what : shifted : more) = do
      Open n open <- XS.get
      case open of
        Just q | readMaybe number == Just n -> do
          XS.put (Open n Nothing)
          let shift' = shifted == "1"
          case (what, more) of
            ("row", [i]) | Just at <- readMaybe i -> maybe (pure ()) (`then'` shift') (listToMaybe (drop at (rows q)))
            ("words", _ : _) -> maybe (pure ()) (\f -> f shift' (unwords more)) (written q)
            _ -> pure ()
        _ -> pure ()
    answer _ = pure ()
