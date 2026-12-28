# The documentation site

Static pages about Kazahana, made by one Python script from the pages in `pages/` and from the
desktop itself. It needs Python 3.11 and nothing else.

```sh
site/build --serve    # builds it, shows it at http://localhost:8930, builds again after a change
site/build            # only builds it, into site/out, which is not committed
KAZAHANA_SITE=https://example.org/kazahana/ site/build    # with that address on every page, a sitemap and a picture for sharing; the workflow does this
site/check            # follows every link and weighs the pages; --outside follows links to other sites too
site/grow             # adds a page, a key, a theme and more to a copy, and looks whether each turns up
node --test site/pace.test.mjs    # the movement at 60, 120 and 144 pictures a second, and on a slow card
node --test site/suikin.test.mjs  # the sounds, held to the bounds of suikin/src/tests.rs
node --test site/sums.test.mjs    # the sums and the search of the notes, held to what Utakata says
node --test site/sift.test.mjs    # the search of the modules, held to xmonad/modules.toml
```

`site/out/index.html` can also be opened as a file.

## What comes from where

| | |
| --- | --- |
| The words | `pages/*.page`, one file for each page |
| The changelog | `releases/*.page`, one file for each release |
| The version | `VERSION` at the top of the repository. |
| The parts, their picture and their openings | the heads of their pages, drawn by `parts.py` |
| The keys | `keys/keys.toml`. A key in a page that is not in there stops the build |
| The looks and their wallpapers | the island's `themes/index.json` and the folders of `wallpapers/wallpapers`. A look whose theme has `walls` shares those of another |
| Colours, fonts, contrast | `themes/*.toml`. A colour that cannot be read on its ground is moved until it can |
| Movement | `seseragi/water.mjs` and the sums of its effects, put into the script as they are |
| Wallpapers, the bird, soap, splash, ring | the desktop's own shaders, rewritten for the browser by `shaders.py`; a page loads only those it draws with |
| Commands, characters, some tables | `watari/src/main.rs` and the Markdown files, read by the build |
| Pictures of the desktop | `docs/shots`; each look shows its own, or the nearest there is |
| How it looks and behaves | `look/*.css` and `look/*.js`, each joined in the order of their numbers |
| Sounds | the score and the numbers of `suikin/src`, translated by `suikin.py` and played by `suikin.js`. `heard.js` says when: as on the desktop, and only after a click or a key. They come once a page stands. A line of Rust it does not understand stops the build |
| Suikin's two demos | `jar.js`. Only Suikin's page loads it |
| The drops of Seseragi | `fluid.js`, with the sums of `seseragi/water.mjs`. Only Seseragi's page loads it |
| Bars and round glasses that fill | `liquid.js`, with the sums of `kasa.mjs` and `bowl.mjs`. Only Seseragi's page loads it |
| The bar to arrange | `bar.js`, with the island's `signs.mjs`. Only Onogoro's page loads it |
| The notes | `note.js`. What it works out is a small part of what Utakata can, in `sums.mjs`. Only Utakata's page loads it |
| The ring and its covers | `ring.js`, with the island's `hues.mjs`. Only Uneri's page loads it |
| Enaga's question for a star | `star.js`; it asks once, after somebody has played with a demo or at the end of a page. That is in `look/85-star.js`, the address is `ADDRESS` in `build` |
| What one can leave out | `parts.toml` |
| The Starter Kit | `kit.py` reads it all: the versions from `versions.toml`, the modules from `xmonad/modules.toml`, a recipe from each file in `recipes/` of the xmonad config, and what a module of `lib/Custom` is for from its first comment. What is missing stops the build |
| The search of the modules | `modules.js`, with the sums of `sift.mjs`. Only the page Modules loads it. The list is in the page itself, so it is there without JavaScript |
| Fonts and small wallpapers | `assets/`, made by `site/prepare` and committed |

So after a change of a key, a colour, a command or a shader the site only has to be built again.
Two things are made by hand, and the build says so when they are missing: `site/prepare walls` after
a new wallpaper, and `site/prepare fonts FOLDER` when a page has a Japanese sign that the small font
lacks or a theme has another font.

## A page

```text
title: Minato
seek: the title in the browser's tab and in a search engine, in words that people look for
short: the name in lists, if another
sign: 港
group: The parts
order: 210
says: One line under the title.
what: the line in the list of parts
find: more words for the search
---
! The first paragraph, a little larger.

## A heading {#its-own-anchor}

Text with **bold**, `code`, [a link](keys#windows) and keys: {M-S-w} from keys.toml, {=Tab} any other.
```

`group` and `order` say where it stands in every list; the groups stand in the order of their first
pages. A page with `what` is in the list of parts, and one with `first: yes` is offered by the search
before anything is written. `version: yes` puts the version under the title, `toc: no` leaves out "On this page". Nothing else has to know of a new page. Lists, tables and fences are as in
Markdown. Besides:

| | |
| --- | --- |
| `::shot name \| what one sees \| caption \| crop` | a picture from `docs/shots`; crop is `panel`, `wide` or `all` |
| `::keys Windows`, `::keys M-p M-c` | a group of keys, or some of them |
| `::watari Looks` | a group of Watari's commands |
| `::table FILE \| Heading` | the first table after a heading of a Markdown file |
| `::feels`, `::swatches dark`, `::allkeys` | lists made from the desktop |
| `::voices`, `::without` | the numbers of Suikin's sets; the parts of `parts.toml` with a switch each |
| `::themes`, `::wallpapers`, `::layouts`, `::widgets` | the same, with the desktop's own words |
| `::: themes` … `:::` | the same with better words for some: lines of `Name \| words`, or `Name \| sign \| words`. A name that is not there stops the build |
| `{count widgets}`, `{count wallpapers}`, `{count parts}` | the number, counted by the build from the lists above |
| `{count modules}`, `{count contrib}`, `{count differs}`, `{version niri}` | how many modules there are, or a package or a state has; a version from `versions.toml` |
| `::versions`, `::modules`, `::states`, `::recipes` | the lists of the Starter Kit |
| `::lines MyLayouts.hs \| choice =` | some lines of the xmonad config, from the one that has these words to the next empty one, or to the one with a third entry. A path with a slash is from the top of the repository |
| `::demo M-<Space> M-j` | inside `::: piece desk`: the lines of the config behind these keys. The demo lights the one that ran |
| `::: customs` … `:::` | the modules of `lib/Custom`, by lines of `Heading \| MyA MyB`. One that no line names is still listed |
| `::: opening` … `:::` | what stands under the title, on the wallpaper |
| `::find more words` | after a heading: what else someone may call this section when searching |
| `::: piece desk` … `:::` | something alive from `look/70-pieces.js`; what is inside shows without JavaScript |
| `::: panels` … `:::` | several pictures, one at a time |
| `::: aside` … `:::` | a note at the side |
| `::parts`, `::roll` | the picture of the parts; all of them with word, reason and what each gives |
| `::releases` | every release, the newest first |
| `::act dark garyu \| M-<Return> M-<Space>` | begins a scene, see below |

## The start page

The start page is a sequence of scenes, each one window high, on the wallpaper alone. `::act LOOK SCENE | KEYS`
begins one. While it is in sight the site has that look and wallpaper, and its keys come up at the lower
left. A living piece may play them (event `play`; the tiling demo does). Every `##` gets a card of its own,
the living piece stands on the wallpaper.

A visitor who has chosen a look keeps it, and with less motion the look never changes by itself, i.e. the
scenes only change it as long as nothing was chosen. The code is `look/65-acts.js`, the layout
`look/80-start.css`.

## A piece that only one page needs

Its script is a file of its own beside this one, and `OWN` in `build` says which pieces it is for: only their pages load it, so
that the start page does not grow. A `.css` of the same name comes with it. It stays when somebody goes on to
another page, so no class in it may have a name that is used elsewhere. A line `module("Kasa", "seseragi/effects/kasa.mjs");`
stands for the desktop's own sums, which the build puts there. What it answers to is still in `look/70-pieces.js`, for the list of all keys.

A piece near the top of a page needs its height as `--soon` in `look/40-pieces.css`: the page keeps that much room until
the script comes, and what is below does not jump on a slow connection.

## A part

The parts with Japanese names have more in the heads of their pages. `parts.py` makes the
picture, the openings, "Connections" and the way to the next part from it, and stops the build when
something is missing. Wherever a text names a part, the build makes the link, with the sign the first time.

| | |
| --- | --- |
| `said` | how it is said, by syllables |
| `what` | `role: what it does`; the role stands under its name in the picture |
| `word`, `why` | what the word means, and why this part has it |
| `gives` | `part what; part what`: what it does for others. What it gets is counted from theirs |
| `try` | one line under the living thing |
| `::: stage piece` … `:::` | the living thing itself, first in the page |

Another part needs a page like that, a place in `PLACES` and a drawing in `DRAWN`. The rows, the counts in the
texts and the ways from part to part follow by themselves. The picture is
full: for one more, others have to move closer. A new sign needs `site/prepare fonts` as well.

## A release

The file without a date is the next release. The page calls it "Unreleased", under the number in `VERSION`.
To make the release, write that number as `title:` and `date: 2027-01-31` into its head. The build stops when no file
belongs to the number in `VERSION`. Begin what a reader has to do themself with `**Action required:**`, compare "Known Limits"
with `pages/tested.page`, and start a new file without a date for the next one.

## What it weighs and how it was measured

Measured on 26 December 2026 on an Apple M5 Max, in the WebKit of macOS. "Packed" is `gzip -9`, as a
server sends it; fonts and pictures are packed already.

The start page at 1440x900, all it has fetched before anything is pressed, from the browser's own
list (`performance.getEntriesByType("resource")`):

| Look | Files | Bytes | Packed |
| --- | --- | --- | --- |
| Dark | 13 | 519 KB | 222 KB |
| Light | 13 | 515 KB | 219 KB |
| Ukiyo | 14 | 476 KB | 182 KB |
| Ukiyo light | 14 | 477 KB | 183 KB |

The scenes farther down fetch their wallpapers and pictures as one comes near.

Pictures have one size only: they are cropped, and a dense screen needs every dot of them.
`site/check` has limits for a page, the style, the script and the first page without that picture.
They are about a quarter above what there was when they were set.

| Ten times the pages (`site/grow --pages 288`) | 36 pages | 324 pages |
| --- | --- | --- |
| Building | 0.2 s | 0.8 s |
| `index.html`, packed | 12 KB | 16 KB |
| `minato.html`, packed | 5 KB | 8 KB |
| The search's list, packed, fetched when it is opened | 46 KB | 230 KB |

| A key pressed in the search | Median | 95 of 100 | Most |
| --- | --- | --- | --- |
| 381 entries, in WebKit with the layout | 1 ms | 2 ms | 9 ms |
| 3750 entries, in WebKit with the layout | 2 ms | 3 ms | 5 ms |
| 3750 entries, only the search, in Node | 2.0 ms | 2.9 ms | 9.8 ms |

WebKit's clock counts whole milliseconds. The first letter waits for the list to be read once, about
18 ms with 3750 entries (measured in Node).

- **Movement** is counted in time, not in pictures. At 60, 120 and 144 a second a spring is at most
  0.2 % of its way apart, and ends in the same place (`pace.test.mjs`).
- **A slow graphics card** gets fewer dots after 5 to 10 slow pictures, and never more again in the
  same visit. If fewer dots do not help, they come back. This is tested with made-up times, not on
  such a card.
- **At rest nothing is drawn**: from the eighth to the twelfth second there were 0 drawings on the
  start page, the pages of the parts and the keys.
- **The wallpaper at rest** has up to 3840x2160 dots, which take 3 to 6 ms once; moving, it has up to
  2560x1600.
- **The start page while it scrolls**, 9 pixels a frame over 6100 pixels: median 17 ms a frame, 95 of 100 within
  21 ms. A frame at the beginning and one or two at the end of each change of the look take 40 to 60 ms.
- **Contrast**: the text of every page has at least 4.5 to 1, in every look 1280 pixels wide,
  and in Catppuccin and Ukiyo in three widths. The
  openings are not in this count, because their ground is the wallpaper.

## The film

`::film` in `pages/index.page` is its place, the first scene after the title. Until the film is there, it is a
screenshot of the desktop with a line that says so. Put the film in `assets/`, and in `directive()` in `build`
a `<video controls preload="none" poster>` into the frame, in place of the pictures.

## Publish it

`.github/workflows/pages.yml` builds it and puts it on GitHub Pages, when somebody presses "Run workflow" and never by
itself. Its first lines say what to set before the first time.
