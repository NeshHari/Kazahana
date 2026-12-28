-- | The look of borders, tabs and the letters for picking a window, and joining a
-- window to the nearest one as tabs.
module Custom.MyDecorations where

import Custom.MyAccent
import Custom.MyCatppuccin
import Data.List (dropWhileEnd, sortOn)
import Data.Set qualified as Set
import XMonad hiding (borderWidth)
import XMonad.Actions.EasyMotion
import XMonad.Layout.Tabbed
import XMonad.Layout.SubLayouts (GroupMsg (..))
import XMonad.StackSet qualified as W

myBorderWidth :: Dimension
myBorderWidth = 2

myNormalBorderColor :: String
myNormalBorderColor = xwUnfocus

myFocusedBorderColor :: String
myFocusedBorderColor = xwFocus

-- | How round tabs are: fully, like the bar's. The border counts too, so this is half of
-- decoHeight. xmonad.hs hands it to roundedDecorations.
myTabRadius :: Dimension
myTabRadius = 19

-- | The tabs over a tile, in this accent. The border is clear: it is the room round each
-- tab. Only the tab in front has a colour, the others have the theme's ground.
myTabConfig :: String -> Theme
myTabConfig accent =
  def
    { activeColor = accent,
      inactiveColor = xwGround,
      urgentColor = xwUrgent,
      activeBorderColor = "#00000000",
      inactiveBorderColor = "#00000000",
      urgentBorderColor = "#00000000",
      activeBorderWidth = 4,
      inactiveBorderWidth = 4,
      urgentBorderWidth = 4,
      activeTextColor = over accent,
      inactiveTextColor = xwSoft,
      urgentTextColor = over xwUrgent,
      fontName = "xft:sans-serif Bold:size=12",
      decoHeight = 38
    }

-- | Cuts a title that is too long, and shows that it did. The spaces keep it off the
-- edges of its tab.
data Cut = Cut

instance Show Cut where show _ = ""

instance Read Cut where readsPrec _ s = [(Cut, s)]

instance Shrinker Cut where
  shrinkIt _ title' = map room (title' : [dropWhileEnd (== ' ') (take n title') ++ "…" | n <- [length title' - 1, length title' - 2 .. 1]]) ++ [""]
    where room t = "  " ++ t ++ "  "

-- | Joins the focused window and the nearest one as tabs. Windows that are
-- already tabs of the same tile do not count.
joinNear :: X ()
joinNear = withFocused $ \here -> do
  shown <- gets mapped
  others <- gets (filter (\w -> w /= here && w `Set.member` shown) . W.index . windowset)
  let place w = withDisplay $ \d -> io ((\a -> [fromIntegral (wa_x a), fromIntegral (wa_y a), fromIntegral (wa_width a), fromIntegral (wa_height a)]) <$> getWindowAttributes d w) :: X [Int]
      far [x, y, w, h] [x', y', w', h'] = (max 0 (max (x' - x - w) (x - x' - w')) + max 0 (max (y' - y - h) (y - y' - h')), abs (2 * x' + w' - 2 * x - w) + abs (2 * y' + h' - 2 * y - h))
      far _ _ = (0, 0)
  me <- place here
  near <- filter ((/= me) . snd) <$> mapM (\w -> (,) w <$> place w) others
  case sortOn (far me . snd) near of
    (w, _) : _ -> sendMessage (Merge here w)
    [] -> pure ()

-- | The letters over the windows for M-g and M-x: chips in the accent, like the tab in
-- front. "sans-serif" is the theme's own font (watari fonts). They are small
-- because xK_S would want Shift. With fifteen of them one key is enough nearly always.
emConf :: X EasyMotionConfig
emConf = do
  accent <- accentNow
  pure
    def
      { txtCol = over accent,
        bgCol = accent,
        borderCol = xwGround,
        sKeys = AnyKeys [xK_s, xK_d, xK_f, xK_j, xK_k, xK_l, xK_a, xK_g, xK_h, xK_e, xK_i, xK_w, xK_o, xK_r, xK_u],
        cancelKey = xK_Escape,
        emFont = "xft:sans-serif Heavy:size=38",
        overlayF = textSize . (+ 12),
        borderPx = 4,
        -- 8 inside the border, as the windows have (myCornerRadius in MyEffects)
        cornerPx = 12
      }
