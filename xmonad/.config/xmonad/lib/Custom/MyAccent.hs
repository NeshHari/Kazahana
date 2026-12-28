-- | The accent the island sent last, and what is readable on it.
module Custom.MyAccent (Accent (..), accentNow, over) where

import Custom.MyCatppuccin
import Data.List (maximumBy)
import Data.Ord (comparing)
import Numeric (readHex)
import XMonad
import XMonad.Util.ExtensibleState qualified as XS

-- | The colours of the border, from the accent to its companion, as the island last
-- sent them. Kept over a restart.
newtype Accent = Accent String deriving (Read, Show)

instance ExtensionClass Accent where
  initialValue = Accent ""
  extensionType = PersistentExtension

-- | The accent alone. Until the island has sent one, the theme's colour for the focus.
accentNow :: X String
accentNow = XS.gets $ \(Accent sent) -> case words sent of
  colour' : _ | length colour' == 7 -> colour'
  _ -> xwFocus

-- | The ink for text on this colour: the theme's ground, or what is clearer.
over :: String -> String
over fill
  | contrast xwGround fill >= 4.5 = xwGround
  | otherwise = maximumBy (comparing (contrast fill)) ["#11111b", xwSurface, xwGround]

contrast :: String -> String -> Double
contrast a b = (max x y + 0.05) / (min x y + 0.05)
  where (x, y) = (light a, light b)

light :: String -> Double
light = sum . zipWith (*) [0.2126, 0.7152, 0.0722] . map linear . channels
  where linear v = if v <= 0.04045 then v / 12.92 else ((v + 0.055) / 1.055) ** 2.4

channels :: String -> [Double]
channels ('#' : r : r' : g : g' : b : b' : _) = [fromIntegral n / 255 | two <- [[r, r'], [g, g'], [b, b']], (n, _) <- take 1 (readHex two :: [(Int, String)])]
channels _ = [0, 0, 0]
