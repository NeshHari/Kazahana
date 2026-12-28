# The wallpapers' contrast

Written by `node wallpapers/contrast.mjs`, which measures the pictures that
`wallpapers/draw` made: the terminal's writing over its own background (at the
theme's opacity) over the spot where that is hardest to read, the brightest in a
dark theme and the darkest in a light one. Blur only makes that spot less
extreme. Writing needs 7:1, secondary writing 4.5:1. `tests/check/stills`
measures the scenes in motion in the same way.

| Theme | Wallpaper | Worst spot | Opacity | Writing | Secondary | Opacity needed |
|---|---|---|---|---|---|---|
| dark | garyu | `#fffdba` | 0.86 | 8.86:1 | 5.76:1 | 0.80 |
| dark | nagisa | `#faffff` | 0.86 | 8.76:1 | 5.69:1 | 0.80 |
| light | garyu | `#fdb7a1` | 0.88 | 7.12:1 | 5.57:1 | 0.85 |
| light | nagisa | `#71d5eb` | 0.88 | 7.10:1 | 5.56:1 | 0.86 |
| ukiyo | susuki | `#f1e6c9` | 0.86 | 10.47:1 | 6.29:1 | 0.76 |
| ukiyo | yoake | `#f4ead1` | 0.86 | 10.39:1 | 6.23:1 | 0.77 |
| ukiyo-light | susuki | `#2c2830` | 0.88 | 10.74:1 | 7.73:1 | 0.68 |
| ukiyo-light | yoake | `#3d3843` | 0.88 | 10.95:1 | 7.87:1 | 0.65 |
| rose-pine | garyu | `#ffffbb` | 0.86 | 8.90:1 | 4.72:1 | 0.85 |
| rose-pine | nagisa | `#fffcfb` | 0.86 | 8.84:1 | 4.69:1 | 0.85 |
| rose-pine-light | garyu | `#5a91a1` | 0.88 | 7.71:1 | 4.65:1 | 0.85 |
| rose-pine-light | nagisa | `#9dd0d5` | 0.88 | 8.26:1 | 4.98:1 | 0.65 |
| gruvbox | susuki | `#f3edbb` | 0.88 | 7.14:1 | 5.24:1 | 0.88 |
| gruvbox | yoake | `#f0e1b6` | 0.88 | 7.27:1 | 5.34:1 | 0.87 |
| gruvbox-light | susuki | `#3b291a` | 0.88 | 7.92:1 | 6.10:1 | 0.82 |
| gruvbox-light | yoake | `#2f4538` | 0.88 | 8.10:1 | 6.24:1 | 0.80 |
