-- | A window that is visible on every workspace of its screen. It is one window
-- that comes along, not a copy on each (XMonad.Actions.CopyWindow): the island
-- would count every copy, and Watari would move every copy to another desktop.
module Custom.MyEverywhere (everywhere, stick, isEverywhere, everywherePart, identifierOf) where

import Control.Monad (forM_, unless, when)
import Custom.MyPart
import Data.ByteString.Char8 qualified as B8
import Data.IORef (readIORef)
import Data.Map.Strict qualified as M
import XMonad
import XMonad.River.State (RiverState (..))
import XMonad.River.Types (RiverWindow (..))
import XMonad.StackSet qualified as W
import XMonad.Util.ExtensibleState qualified as XS
import XMonad.Util.NamedScratchpad (scratchpadWorkspaceTag)

-- | The windows, by the identifier the compositor gives them, which survives M-q, and the
-- screen each belongs to.
newtype Everywhere = Everywhere (M.Map String Int) deriving (Read, Show)

instance ExtensionClass Everywhere where
  initialValue = Everywhere M.empty
  extensionType = PersistentExtension

identifierOf :: Window -> X (Maybe String)
identifierOf w = do
  known <- io . readIORef =<< asks (riverWindows . riverState)
  pure (B8.unpack <$> (rwIdentifier =<< M.lookup w known))

-- | Turns it on, or off again: then the window stays on this workspace.
everywhere :: Window -> X ()
everywhere w = do
  is <- isEverywhere w
  name' <- identifierOf w
  whenJust name' $ \n -> if is then XS.modify (\(Everywhere m) -> Everywhere (M.delete n m)) else stick w

stick :: Window -> X ()
stick w = do
  name' <- identifierOf w
  S screen <- gets (W.screen . W.current . windowset)
  whenJust name' $ \n -> XS.modify (\(Everywhere m) -> Everywhere (M.insert n screen m))

isEverywhere :: Window -> X Bool
isEverywhere w = do
  Everywhere m <- XS.get
  maybe False (`M.member` m) <$> identifierOf w

everywherePart :: Part
everywherePart = (part "windows on every workspace") {changed = follow}

follow :: X ()
follow = do
  Everywhere m <- XS.get
  unless (M.null m) $ do
    set <- gets windowset
    names <- mapM (\w -> (,) w <$> identifierOf w) (W.allWindows set)
    let there = M.fromList [(n, w) | (w, Just n) <- names]
        shown = M.fromList [(W.tag (W.workspace s), W.screen s) | s <- W.screens set]
        known = M.intersection m there
    forM_ (M.toList known) $ \(n, screen) -> whenJust (M.lookup n there) $ \w ->
      whenJust (W.findTag w set) $ \tag -> case M.lookup tag shown of
        -- It was moved to another screen and belongs there now.
        Just (S here) -> when (here /= screen) $ XS.modify (\(Everywhere m') -> Everywhere (M.insert n here m'))
        Nothing | tag /= scratchpadWorkspaceTag -> windows $ \s -> maybe s (\to -> bring to w s) (W.lookupWorkspace (S screen) s)
        _ -> pure ()
    -- Forget the closed ones.
    when (M.size known /= M.size m) $ XS.modify (\(Everywhere m') -> Everywhere (M.intersection m' there))

-- | Moves a window to the end of that workspace. It does not take the focus, and
-- one that floats keeps floating.
bring :: WorkspaceId -> Window -> WindowSet -> WindowSet
bring to w s = W.mapWorkspace join (W.delete' w s)
  where
    join ws
      | W.tag ws /= to = ws
      | otherwise = ws {W.stack = Just (maybe (W.Stack w [] []) (\st -> st {W.down = W.down st ++ [w]}) (W.stack ws))}
