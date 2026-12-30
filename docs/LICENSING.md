# What is under which licence

Copyright (C) 2026 NeshHari, for everything here that is not by others. This page is a guide in plain words; what counts are the licence
texts themselves. Nobody who wrote it is a lawyer.

| What | Licence | Its text |
| --- | --- | --- |
| **All code of our own**: Minato, Watari, Utakata, Rokoku, Seseragi, Suikin, the island, the scripts, settings, themes, checks and docs, and whatever no other line here names | GPL-3.0-or-later | [LICENSE](../LICENSE) |
| `patches/` and `xmonad/`, which build on xmonad | BSD-3-Clause | [patches/LICENSE](../patches/LICENSE), [xmonad/LICENSE](../xmonad/LICENSE) |
| **The finished pictures**: the still wallpapers in `wallpapers/wallpapers/` and their small copies in `site/assets/walls/` and the island's `door/small/`, the banners, social card, diagram and animations in `docs/art/`, the screenshots in `docs/shots/` | CC BY-SA 4.0 | [wallpapers/LICENSE](../wallpapers/LICENSE), the same in `docs/art/` and `docs/shots/` |
| The name Kazahana, the logo and Enaga the bird as its mascot | not given with any of these | [BRANDING.md](../BRANDING.md) |
| Minato's own protocol, `minato/protocols/minato-looks-v1.xml` | MIT | in the file itself |
| What others made | its own | [THIRD-PARTY.md](../THIRD-PARTY.md); `minato/vendor/` stays MIT |

"GPL-3.0-or-later" means: this program is free software: you can redistribute it and/or modify it under the terms of the GNU General
Public License as published by the Free Software Foundation, either version 3 of the License, or (at your option) any later version. It
is distributed in the hope that it will be useful, but WITHOUT ANY WARRANTY; without even the implied warranty of MERCHANTABILITY or
FITNESS FOR A PARTICULAR PURPOSE. See the GNU General Public License for more details.

## Where the line runs

- **A picture is a picture, and what draws it is code.** `wallpapers/draw`, every `.qml`, `.mjs`, `.py` and `.sh`, and every shader, also
  those in `docs/art/thumbnail/`, are under the GPL. That goes for the living wallpapers, the bird on the lock and Seseragi too.
- The sounds are computed by Suikin while you hear them. There are no sound files, so they go with the code.
- The desktop's fonts are fetched when you install, and keep their own licences: the SIL Open Font License for the letters, the Apache License 2.0 for
  the symbols (Material Symbols). Only the documentation site has fonts in this repository: parts of five, in `site/assets/fonts/`, under the SIL Open
  Font License, with the notice of each beside them.
- Files generated into `xmonad/` (`MyCatppuccin.hs`, `MyKeyList.hs` and `MyMotion.hs`, built by `themes/build`, `keys/build` and `seseragi/build`) are under BSD-3-Clause with the rest of `xmonad/`.
- Files that lie in a folder with a `LICENSE` of its own follow that one, unless they are code in a folder of pictures.

## If you send something in

It comes in under the licence of the place it goes to, and stays yours: see [CONTRIBUTING.md](../.github/CONTRIBUTING.md).
