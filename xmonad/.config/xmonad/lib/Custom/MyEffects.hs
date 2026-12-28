-- | How windows look and move: round corners, shadows, blur and springs, and less
-- motion if that is chosen. Minato, the compositor, draws all of it.
module Custom.MyEffects (withEffects, calmPart, atOnce) where

import Control.Exception (IOException, try)
import Control.Monad (when)
import Data.Time.Clock.POSIX (POSIXTime, getPOSIXTime)
import XMonad
import XMonad.Hooks.WindowEffects
import XMonad.River (setBarSpring)
import XMonad.StackSet qualified as W
import XMonad.Util.ExtensibleState qualified as XS
import Custom.MyCatppuccin (xwShadow)
import Custom.MyMotion
import Custom.MyPart
import Custom.MyTerminal (isTerminal)
import Numeric (readHex)
import System.Directory (XdgDirectory (XdgState), getXdgDirectory)

-- | Adds the window effects. If less motion was chosen, that is applied after their own
-- startup hook, which sets the spring of the tab bars.
withEffects :: XConfig l -> XConfig l
withEffects conf = c {startupHook = startupHook c <> (io calmKept >>= calm)}
  where
    c = withWindowEffects myEffects conf

myEffects :: EffectsConfig
myEffects =
  def
    { windowLook = do
        look <- myLook <$> defaultLook
        -- Ghostty is slightly transparent, see background-opacity in its config
        glass <- isTerminal <||> className =? "quick.commands"
        still <- isPlaced
        used <- isInUse
        Calm less <- liftX XS.get
        let lift l = if used then l else l {fxShadow = lower <$> fxShadow l}
        pure . (if less then atRest else id) . lift . (if still then \l -> l {fxSpring = Nothing} else id) $ if glass then look {fxBlur = 1} else look,
      barSpring = Just (Spring tileStiffness tileDamping AtOnce AtOnce)
    }
  where
    -- The rest is XMonad.Hooks.WindowEffects' own: windows grow in from a little
    -- smaller, dialogs unroll, workspaces slide up and down, also under three
    -- fingers, and what is put away goes into the island.
    myLook look =
      look
        { fxCornerRadius = myCornerRadius,
          fxShadow = Just myShadow,
          fxSpring = flow <$> fxSpring look
        }
    -- The same spring as the windows of niri and Hyprland, see seseragi/MOTION.md.
    flow s = Spring tileStiffness tileDamping (springShow s) (springHide s)

-- | Less motion: a window is there or gone, with nothing in between. The direction it comes
-- from stays, because a swipe with three fingers still moves the workspaces.
atRest :: WindowEffects -> WindowEffects
atRest look = look {fxSpring = (\s -> s {springStiffness = 0}) <$> fxSpring look, fxCloseFade = 0}

newtype Calm = Calm Bool

instance ExtensionClass Calm where
  initialValue = Calm False

calm :: Bool -> X ()
calm on = do
  XS.put (Calm on)
  setBarSpring (if on then Nothing else barSpring myEffects)

-- | The choice as Watari keeps it in ~/.local/state/xw/calm, for the start.
calmKept :: IO Bool
calmKept = do
  file <- getXdgDirectory XdgState "xw/calm"
  either (const False :: IOException -> Bool) ((== ["on"]) . words) <$> try (readFile file >>= \t -> length t `seq` pure t)

-- | Watari sends _XW_CALM when the choice changes. The refresh applies it to every window.
calmPart :: Part
calmPart = (part "less motion") {hears = [("_XW_CALM", \said -> do
  let on = said == ["on"]
  Calm was <- XS.get
  when (was /= on) (calm on >> refresh))]}

isInUse :: Query Bool
isInUse = ask >>= \w -> liftX (gets ((== Just w) . W.peek . windowset))

-- | The shadow of an unfocused window is smaller and fainter, as if it lay lower.
-- niri and Hyprland come as close to this as they can, see their configs.
lower :: Shadow -> Shadow
lower s = s {shadowRadius = shadowRadius s * 2 `div` 3, shadowY = shadowY s `div` 2, shadowOpacity = shadowOpacity s * 0.6}

-- | A window that must not glide to its next place, and until when. The layout and
-- the effects are sent only after the action has ended, so this ends by time.
newtype Placed = Placed (Maybe (Window, POSIXTime))

instance ExtensionClass Placed where
  initialValue = Placed Nothing

-- | Moves a window without its spring, where something else shows how it gets there.
atOnce :: Window -> X a -> X a
atOnce w act = do
  now <- io getPOSIXTime
  XS.put (Placed (Just (w, now + 0.4)))
  act

isPlaced :: Query Bool
isPlaced = ask >>= \w -> liftX $ do
  Placed placed <- XS.get
  case placed of
    Just (which, until') | which == w -> (< until') <$> io getPOSIXTime
    _ -> pure False

myCornerRadius :: Dimension
myCornerRadius = 8

-- | The theme's shadow, see [shadow] in themes/dark.toml. niri and Hyprland use it
-- too.
myShadow :: Shadow
myShadow = Shadow {shadowRadius = fromIntegral radius, shadowX = x, shadowY = y, shadowColour = hex, shadowOpacity = opacity}
  where
    (radius, x, y, colour, opacity) = xwShadow
    hex = case readHex (drop 1 colour) of
      [(n, "")] -> n
      _ -> 0
