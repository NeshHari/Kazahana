-- | Tests for what runs without a desktop. tests/check/w-xmonad runs them:
--   ghc -ilib test/Unit.hs, from this folder.
module Main (main) where

import Control.Monad (unless)
import Custom.MyCheck
import Custom.MyCrossing
import Custom.MyDesk
import Custom.MyKeyList (myKeys)
import Custom.MyLayouts (myLayoutHook)
import Custom.MyNumbers (numbered, numbers)
import Custom.MyPart
import Custom.MyScreen (lastOn, putBack)
import Data.Map.Strict qualified as M
import System.Exit
import XMonad
import XMonad.Layout.ResizableTile (ResizableTall (..))
import XMonad.River.Wire (ObjectId (..))
import XMonad.StackSet qualified as W

main :: IO ()
main = do
  results <-
    sequence
      [ is "the desk in JSON, every field" (render (desk full)) golden,
        is "a desk with nothing on it" (render (desk bare)) "{\"v\":1,\"since\":0,\"screens\":[],\"focus\":0,\"layout\":\"\",\"ws\":[],\"pads\":[],\"fronts\":{\"n\":0,\"apps\":[]}}",
        is "who came to the front, one after the other" (nextFront full (1, ["mail"]), nextFront full (4, ["mail", "firefox"]), nextFront bare (0, [])) ((2, ["mail", "firefox"]), (4, ["mail", "firefox"]), (1, [""])),
        is "and no more than eight of them" (nextFront full (20, map show [1 .. 8 :: Int])) (21, map show [2 .. 8 :: Int] ++ ["firefox"]),
        is "quotes, a backslash, a line break and é in a title" (render (Text "a\"b\\c\nd é")) "\"a\\\"b\\\\c\\u000ad é\"",
        is "the numbers of a layout" (numbers (ResizableTall 2 (3 / 100) (1 / 4) [] :: ResizableTall Window)) [("main", 2), ("share", 0.25)],
        is "and it reads its own state again" (show (read (show tall) `asTypeOf` tall)) (show tall),
        is "every key can be read, none is there twice" (checkKeys mod4Mask (map fst myKeys)) [],
        is "a key that cannot be read is said" (checkKeys mod4Mask ["M-<Retrun>"]) ["xmonad cannot read the key M-<Retrun>"],
        is "the same key spelt in two ways is said" (length (checkKeys mod4Mask ["M-S-a", "S-M-a"])) 2,
        is "two parts with one name, or one word, are said" (checkConfig mod4Mask [] [ear, ear]) ["two parts are called ear", "two parts listen to _X"],
        is "a part's own key that the desktop has, spelt otherwise, is said" (length (checkConfig mod4Mask [("M-S-a", pure ())] [(part "mine") {binds = [("S-M-a", pure ())]}])) 2,
        layoutComesBack,
        is "how it is to be, in words" (stays asked, hidden asked, M.toList (floats' asked), aways asked, seenOn asked, uses asked, others asked)
          ([Stay "two" True (map ObjectId [5, 3, 9]) (Just (ObjectId 3)) "Tall", Stay "one" False [] Nothing ""], [ObjectId 7], [(ObjectId 3, W.RationalRect (1 / 4) 0 (1 / 2) 1)], [ObjectId 5], ["two", "one"], Just 1, [("Adopted", "x")]),
        is "windows go where they belong, a new one behind them, and one that is gone is not missed" (told (arranged asked crossed)) ([("one", [4], Just 4), ("two", [5, 3, 8], Just 3), ("NSP", [7], Just 7)], [3], "one", "two"),
        is "a second screen that comes back shows what it showed, and the current workspace stays current" (told (putBack ["one", "two"] swapped)) (told (W.view "two" crossed)),
        is "a workspace opened meanwhile stays where it is" (told (putBack ["one", "two"] (W.greedyView "NSP" (W.view "one" crossed)))) (told (W.greedyView "NSP" (W.view "one" crossed))),
        is "the left screen, switched off and on, gets its own workspace back, though it is the second now" (lastOn "RL" [('L', "one"), ('R', "two")], lastOn "RX" [('L', "one"), ('R', "two")]) (["two", "one"], ["one", "two"]),
        is "for another number of screens nothing changes" (told (putBack ["one"] swapped)) (told swapped),
        is "nothing said, nothing changed" (told (arranged (wish "") crossed)) (told crossed)
      ]
  unless (and results) exitFailure
  where
    ear = (part "ear") {hears = [("_X", \_ -> pure ())]}
    tall = numbered (ResizableTall 1 (3 / 100) (1 / 2) [] :: ResizableTall Window)

-- | An arrangement to restore for the windows of `crossed`: 3, 4, 5 and 7 on "one", 8 on "two", two screens.
asked :: Wish
asked = wish "space\ttwo\tfull\t5 *3 9\tTall\nspace\tone\t-\t\t\nfloat\t3\t1/4 0/1 1/2 1/1\nfloat\t4\tx\naway\t5\npads\t7\nshow\ttwo\tone\nuse\t1\nmore\tAdopted\tx\nwhat is this\n"

crossed :: W.StackSet String () Window Int ()
crossed = W.view "one" (foldl (\s (t, w) -> W.insertUp w (W.view t s)) (W.new () ["one", "two", "NSP"] [(), ()]) [("one", ObjectId n) | n <- [3, 4, 5, 7]] `with` ObjectId 8)
  where with s w = W.insertUp w (W.view "two" s)

-- | As xmonad has it when the second screen is back: the workspace that was on it is on the first.
swapped :: W.StackSet String () Window Int ()
swapped = W.greedyView "two" (W.view "one" crossed)

told :: W.StackSet String () Window Int () -> ([(String, [Int], Maybe Int)], [Int], String, String)
told s = ([(t, map number (W.integrate' st), number . W.focus <$> st) | t <- ["one", "two", "NSP"], W.Workspace t' _ st <- W.workspaces s, t == t'], map number (M.keys (W.floating s)), W.currentTag s, maybe "" id (W.lookupWorkspace 0 s))
  where number (ObjectId n) = fromIntegral n

-- | M-q saves the layouts as text. If one cannot read its own text again, every
-- workspace goes back to the first layout.
layoutComesBack :: IO Bool
layoutComesBack = is "the layouts read their own state again" (map (show . fst) back, map snd back) ([text], [""])
  where
    text = show (Layout myLayoutHook)
    back = readsLayout (Layout myLayoutHook) text

is :: (Eq a, Show a) => String -> a -> a -> IO Bool
is what got wanted
  | got == wanted = True <$ putStrLn ("ok: " ++ what)
  | otherwise = False <$ putStrLn ("FAILED: " ++ what ++ "\n  got    " ++ show got ++ "\n  wanted " ++ show wanted)

bare, full :: Desk
bare = Desk {since = 0, screens' = [], inUse = 0, layoutNow = "", modeNow = Nothing, spaces = [], waiting = [], fronts' = (0, [])}
full =
  Desk
    { since = 1700000000000,
      screens' = [Screen' (Rectangle 0 0 1920 1080) 1],
      inUse = 0,
      layoutNow = "Tall",
      modeNow = Just "carry",
      spaces =
        [ Space "one" Nothing "Tabs" [] [],
          Space "two" (Just "mail") "Tall" [("main", 1), ("share", 0.5)] [Win "4278190082" "firefox" "Inbox" (Just 7) (Just "ab12") (Just (Rectangle (-5) 46 900 1000)) ["focus", "front"]]
        ],
      waiting = [Win "4278190090" "quick.commands" "~" Nothing Nothing Nothing []],
      fronts' = (3, ["", "firefox"])
    }

golden :: String
golden =
  "{\"v\":1,\"since\":1700000000000,\"screens\":[{\"x\":0,\"y\":0,\"w\":1920,\"h\":1080,\"ws\":1}],\"focus\":0,\"layout\":\"Tall\",\"mode\":\"carry\",\"ws\":["
    ++ "{\"name\":\"one\",\"layout\":\"Tabs\",\"wins\":[]},"
    ++ "{\"name\":\"two\",\"label\":\"mail\",\"layout\":\"Tall\",\"numbers\":{\"main\":1.000,\"share\":0.500},\"wins\":[{\"id\":\"4278190082\",\"app\":\"firefox\",\"title\":\"Inbox\","
    ++ "\"pid\":7,\"shot\":\"ab12\",\"x\":-5,\"y\":46,\"w\":900,\"h\":1000,\"focus\":true,\"front\":true}]}],"
    ++ "\"pads\":[{\"id\":\"4278190090\",\"app\":\"quick.commands\",\"title\":\"~\"}],\"fronts\":{\"n\":3,\"apps\":[\"\",\"firefox\"]}}"
