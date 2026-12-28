-- | Not a recipe: the font and the theme's colours for what xmonad-contrib draws itself. Several
-- recipes use it, and yours can too.
module Look (prompt, grid, tree, words') where

import Custom.MyCatppuccin
import XMonad
import XMonad.Actions.GridSelect (GSConfig (..), HasColorizer, navNSearch)
import XMonad.Actions.ShowText (ShowTextConfig (..))
import XMonad.Actions.TreeSelect (TSConfig (..))
import XMonad.Prompt (ComplCaseSensitivity (..), XPConfig (..), XPPosition (..))
import XMonad.Prompt.FuzzyMatch (fuzzyMatch, fuzzySort)

-- | "sans-serif" is the theme's own font, which `watari fonts` changes.
font' :: Int -> String
font' size = "xft:sans-serif:size=" ++ show size

-- | A prompt along the lower edge, because the bar is above. The letters typed can lie apart in the
-- name, and Return takes the first one that matches.
prompt :: XPConfig
prompt =
  def
    { font = font' 14,
      bgColor = xwSurface,
      fgColor = xwText,
      bgHLight = xwFocus,
      fgHLight = xwGround,
      borderColor = xwFocus,
      promptBorderWidth = 2,
      position = Bottom,
      height = 48,
      alwaysHighlight = True,
      maxComplRows = Just 10,
      maxComplColumns = Just 1,
      complCaseSensitivity = CaseInSensitive,
      searchPredicate = fuzzyMatch,
      sorter = fuzzySort
    }

-- | GridSelect. Letters search at once, the arrows and Tab move.
grid :: HasColorizer a => GSConfig a
grid =
  def
    { gs_cellheight = 56,
      gs_cellwidth = 260,
      gs_font = font' 12,
      gs_bordercolor = xwGround,
      gs_colorizer = \_ here -> pure (if here then (xwFocus, xwGround) else (xwSurface, xwText)),
      gs_navigate = navNSearch
    }

-- | TreeSelect, over the whole screen.
tree :: TSConfig a
tree =
  def
    { ts_background = pixel "ff" xwGround,
      ts_font = font' 13,
      ts_node = (pixel "ff" xwText, pixel "ff" xwSurface),
      ts_nodealt = (pixel "ff" xwText, pixel "ff" xwRaised),
      ts_highlight = (pixel "ff" xwGround, pixel "ff" xwFocus),
      ts_extra = pixel "ff" xwSoft,
      ts_node_width = 260,
      ts_node_height = 40,
      ts_originX = 120,
      ts_originY = 120
    }
  where
    pixel opacity colour' = read ("0x" ++ opacity ++ drop 1 colour')

-- | A word in the middle of the screen, for ShowText.
words' :: ShowTextConfig
words' = STC {st_font = font' 28, st_bg = xwSurface, st_fg = xwText}
