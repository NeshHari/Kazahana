{-# LANGUAGE LambdaCase #-}

-- | A program that asks for the whole screen gets it, over the bar too: a video in a
-- browser, F11, a slide show. When it no longer wants it, its window goes back to where it
-- was, into the tiles or to its place if it floated. M-S-f is for programs that cannot ask.
module Custom.MyFullscreen (fullscreenPart) where

import Control.Monad (unless, when)
import Custom.MyEverywhere (identifierOf)
import Custom.MyPart
import Data.Map.Strict qualified as M
import Data.Maybe (fromMaybe)
import Data.Monoid (All (..))
import XMonad
import XMonad.Hooks.ManageHelpers (isFullscreen)
import XMonad.River (informFullscreen)
import XMonad.StackSet qualified as W
import XMonad.Util.ExtensibleState qualified as XS
import XMonad.Util.Minimize (Minimized (..))

-- | The windows that asked, by the identifier that survives M-q, and where each floated
-- before, if it did.
newtype Asked = Asked (M.Map String (Maybe W.RationalRect)) deriving (Read, Show)

instance ExtensionClass Asked where
  initialValue = Asked M.empty
  extensionType = PersistentExtension

fullscreenPart :: Part
fullscreenPart =
  (part "fullscreen")
    { happens = \case
        WindowFullscreenChanged w wants -> All True <$ whenX (isClient w) (if wants then give w else takeBack w)
        _ -> pure (All True),
      -- It asked before it was there: MyManagement gives it the screen, and this remembers it.
      rules = isFullscreen --> (ask >>= \w -> liftX (note w Nothing) >> idHook),
      changed = forget
    }

whole :: W.RationalRect
whole = W.RationalRect 0 0 1 1

called :: Window -> X String
called w = fromMaybe (show w) <$> identifierOf w

note :: Window -> Maybe W.RationalRect -> X ()
note w place = called w >>= \n -> XS.modify (\(Asked m) -> Asked (M.insert n place m))

-- | Where it floats, if it does. One that is put away has its place in 'Minimized' until it comes back.
placeOf :: Window -> X (Maybe W.RationalRect)
placeOf w = XS.gets (M.lookup w . rectMap) >>= maybe (gets (M.lookup w . W.floating . windowset)) pure

placeAt :: Window -> Maybe W.RationalRect -> X ()
placeAt w place = do
  away <- XS.gets (M.member w . rectMap)
  if away
    then XS.modify (\m -> m {rectMap = M.insert w place (rectMap m)})
    else windows (maybe (W.sink w) (W.float w) place)

give :: Window -> X ()
give w = do
  Asked m <- XS.get
  n <- called w
  now <- placeOf w
  if now == Just whole
    then unless (n `M.member` m) (note w Nothing)
    else note w now >> placeAt w (Just whole)
  informFullscreen w True

-- | Many programs say at their start that they do not want the screen, so nothing happens to a
-- window that never asked. Nor to one that you have tiled or moved meanwhile.
takeBack :: Window -> X ()
takeBack w = do
  Asked m <- XS.get
  n <- called w
  now <- placeOf w
  whenJust (M.lookup n m) $ \before -> do
    XS.put (Asked (M.delete n m))
    when (now == Just whole) $ placeAt w before
  informFullscreen w False

-- | The closed ones.
forget :: X ()
forget = do
  Asked m <- XS.get
  unless (M.null m) $ do
    there <- mapM called =<< gets (W.allWindows . windowset)
    let open = M.filterWithKey (\n _ -> n `elem` there) m
    when (M.size open /= M.size m) $ XS.put (Asked open)
