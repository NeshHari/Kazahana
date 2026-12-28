-- | A name beside the workspace's own: "one" stays "one", so M-1 and your rules still find it. The
-- name appears for a moment when you go there. An empty one takes it away.
--
-- In xmonad.hs, with the other imports and in the list `parts`:
--
-- > import Names (namesPart)
-- > namesPart,
--
-- Keys: M-M1-n asks for the name of this workspace
module Names (namesPart) where

import Control.Monad (when)
import Custom.MyPart
import Look (prompt, words')
import XMonad
import XMonad.Actions.ShowText (flashText, handleTimerEvent)
import XMonad.Actions.WorkspaceNames (getCurrentWorkspaceName, renameWorkspace)
import XMonad.Prompt (XPConfig (..))
import XMonad.StackSet qualified as W
import XMonad.Util.ExtensibleState qualified as XS

-- | The workspace that was shown last, to notice that it is another one.
newtype NamedLast = NamedLast WorkspaceId

instance ExtensionClass NamedLast where
  initialValue = NamedLast ""

namesPart :: Part
namesPart = (part "names") {changed = look, happens = handleTimerEvent, binds = [("M-M1-n", renameWorkspace asked)]}
  where
    -- What was typed counts, also nothing, and not the first of the earlier names.
    asked = prompt {alwaysHighlight = False}
    look = do
      here <- gets (W.currentTag . windowset)
      NamedLast before <- XS.get
      when (here /= before) $ do
        XS.put (NamedLast here)
        getCurrentWorkspaceName >>= mapM_ (flashText words' 1)
