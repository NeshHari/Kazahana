-- Parses every key in xmonad's list the way xmonad does, and checks that none is there twice.
-- Built and run by tests/check/run, against the config in this repo.
import Custom.MyCheck (checkKeys)
import Custom.MyKeyList (myKeys)
import System.Exit
import XMonad (mod4Mask)

main :: IO ()
main = do
  let wrong = checkKeys mod4Mask (map fst myKeys)
  mapM_ putStrLn wrong
  putStrLn (show (length myKeys) ++ " xmonad keys read")
  if null wrong then exitSuccess else exitFailure
