# Files, the clipboard, screenshots

All of this is in [the island](ISLAND.md). (M is Super, the Windows key or Cmd; S is Shift, C Ctrl and M1 Alt.)

## Finding files

**M-v** finds files in your home folder. Type initials, words, `in:projects` or `ext:pdf`. Enter opens a file, Ctrl Enter opens its folder and Ctrl C copies its path. Ctrl R refreshes. The index is kept in memory and dropped when you close the panel. It stops at 100,000 paths or 12 MiB of path text. Hidden folders, build folders and whatever fd’s ignore files name are skipped.

To narrow it down: `=literal` for a substring, `-word` to exclude paths, `kind:image` (also video, audio, document or code), or `ext:jpg,png`.

**Ctrl Space** previews the selected file: a picture, the first page of a PDF, a frame of a film, or the first 8 KiB of code or text. Escape closes the preview first.

**Ctrl S** collects files, across several searches if you like, until you close the panel. Press it again to take one out; Ctrl Shift S takes them all out. Ctrl C copies their paths and Ctrl Shift C copies file links for pasting into a file manager. “Copied” below the island confirms it.

**Ctrl O** makes the selected file smaller, or up to 32 collected ones in turn. You can also drop local files on the finder. Ctrl F cycles through the image formats, Ctrl L sets the longest side, and Ctrl P opens the first result. Still PNG, JPEG and WebP images become WebP. MP4, MOV and M4V clips become H.264/AAC MP4, by default at most 1920 pixels on the long side. The original is never touched or overwritten. A copy is saved only if it is smaller, unless you asked for a size or a format. These copies are for sharing: they lose some quality, and metadata, subtitles and extra video tracks may go too.

In a terminal it is `watari smaller FILE`, or `watari smaller --batch FILES` for several, with a result for each. `--as avif`, `--as jpeg` or `--as png` picks another format (AVIF at most 4096 pixels on its long side; PNG loses nothing), and `--fit 2560` limits the long side to 2560 pixels. A photo of 48 megapixels becomes WebP in under 300 MB of memory.

## The clipboard

**M-y** searches the last 200 things you copied: colours, links, code, files, pictures and text. Up to 750 [are kept](PRIVACY.md#what-you-copied). Beside the list you see all of what will be pasted. ↑ ↓ choose, Shift ↑ ↓ scroll the text, Enter copies the original and Ctrl Enter opens a link or a file. Escape closes the list. A desktop shown live in a window shares the history.

**Ctrl O** on a still image makes a smaller WebP of it in memory and shows its size. Press Ctrl O again to copy that, or Escape to leave the clipboard alone. The original stays in the history.

**What is never kept.** A copy that its program marks as a secret (this needs wl-clipboard 2.3 or newer), and anything copied in a password manager Watari knows, marked or not: `watari clipboard` lists them.

To leave out more programs, press **Ctrl E** in the list, or type "never" in the launcher. Pick from the open and installed programs; from the list, it starts at the one the selected copy came from. Enter leaves a program out or takes it back in, from the next copy on. Ctrl D twice deletes what was kept from it, and Ctrl Shift D twice deletes everything. In the clipboard list itself, Ctrl D twice deletes one copy.

In a terminal it is `watari clipboard never APP` and `watari clipboard keep APP`; `watari clipboard forget from APP` deletes what was kept from a program, and `watari clipboard forget everything` all of it. The programs you leave out are in a plain file, `~/.config/watari/never-kept`, one on each line. When Utakata collects copies, it follows the same list.

Wayland does not say which program copied, so Watari looks at which window was in front, from a second and a half before the copy until a quarter of a second after it. If you copy elsewhere right after leaving a program on the list, that copy is not kept either.

Unless they mark the copy themselves, Watari cannot catch:

- a program that copies in the background;
- a password manager's browser extension or web page, because the window in front is the browser. Leave out the browser if you want that;
- a command in a terminal. `pass -c` up to 1.7.4 does not mark what it copies, so leave out the terminal or do not use `-c`.

## Screenshots and recordings

**Print** takes a screenshot. The screen freezes with the current window selected. Tab selects the next window, and R the same part as last time. The arrow keys move the selection and with Shift they resize it; Alt jumps to the next edge in the picture, Ctrl goes one pixel at a time. Or drag a selection with the mouse: it snaps to the edges of windows and of what is in them, unless you hold Ctrl. Enter takes the picture, and a row of tools appears, each with its letter:

| | |
|---|---|
| **A** arrow · **B** box · **P** pen · **T** text · **N** numbers that count up | Press the letter again for the next kind: an oval, a line, a filled box |
| **M** marker | Follows the lines of the text and stays behind the letters |
| **H** hide | Soft dots, blur or a solid block. The cover is made only from the colours round it, so nothing of what is under it is in the saved file |
| **S** spotlight · **L** magnifier · **R** ruler | Dims the rest; enlarges something small; measures in pixels from edge to edge |
| **I** colour · **W** words | Copies a colour from the picture, or the words in it (read by tesseract on this machine) |
| **G** background | Puts the picture on the theme's colours or your wallpaper, with a margin and a shadow |

You can change what you drew at any time: click it or Tab to it, then move it, resize it by its handles, turn it, duplicate it with D or remove it with Delete. 1 to 7 pick the colour, + and - the size. Things snap to the edges in the picture and to each other; Ctrl turns that off, Shift keeps them straight or square. Ctrl Z and Ctrl Shift Z undo and redo every step, C crops again.

Enter copies the picture, Ctrl S also saves it to Pictures, and the island confirms it. Escape goes back one step, and asks before it throws your drawing away.

**Ctrl Print** saves the part you choose at once, **Ctrl Shift Print** takes the same part as last time without asking, and **Shift Print** takes every screen.

**M-Print** records the screen, a window or a part, chosen as for a screenshot, with the computer's sound, the microphone or no sound. Enter counts to three and starts; M-Print again stops.

Screenshots, recordings and downloads are on the **shelf**, one of the island's widgets. To open it, type "shelf" in the launcher (M-p) or drag a file onto the bar. Arrows choose, Space makes one large, C copies it, P pins it in front, E draws on it, D twice puts it into the bin and U takes it out again.
