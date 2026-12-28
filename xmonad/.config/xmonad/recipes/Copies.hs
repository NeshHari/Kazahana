-- | The same window on several workspaces at once, as tags do in dwm: a chat beside the work, or
-- a film that comes along. M-c closes the window and with it every copy.
--
-- In xmonad.hs, with the other imports and in the list `parts`:
--
-- > import Copies (copiesPart)
-- > copiesPart,
--
-- Keys: M-M1-1 to M-M1-5 copy the window to that workspace, M-M1-c to all, M-M1-S-c leaves only the one here
module Copies (copiesPart) where

import Custom.MyPart
import XMonad
import XMonad.Actions.CopyWindow

copiesPart :: Part
copiesPart =
  (part "copies")
    { binds =
        [ ("M-M1-c", windows copyToAll),
          ("M-M1-S-c", killAllOtherCopies)
        ]
          ++ [("M-M1-" ++ show n, nth n (windows . copy)) | n <- [1 .. 5]]
    }
  where
    nth :: Int -> (WorkspaceId -> X ()) -> X ()
    nth n act = asks (workspaces . config) >>= mapM_ act . take 1 . drop (n - 1)
