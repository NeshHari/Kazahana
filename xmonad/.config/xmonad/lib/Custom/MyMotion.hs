-- | The spring Minato moves windows with, as a unit mass on a spring.
--
-- Written by seseragi/build from seseragi/water.mjs: do not change it here. In the
-- terms of the engine, tile settles in 0.35 s and swings 0.5% past.
module Custom.MyMotion (tileStiffness, tileDamping) where

tileStiffness, tileDamping :: Double
tileStiffness = 223.528
tileDamping = 25.72
