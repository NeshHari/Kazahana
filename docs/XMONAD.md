# The xmonad config

Everything is in [xmonad/.config/xmonad](../xmonad/.config/xmonad). `xmonad.hs` is a list of
**parts**. A part is one module in `lib/Custom` that does one thing.

## Where to change what

All of these are in `lib/Custom`, one place for each. Super+Q builds what you changed and starts it; your windows stay.

| I want to change | It is in |
| --- | --- |
| the gaps | [`MyLayouts.hs`](../xmonad/.config/xmonad/lib/Custom/MyLayouts.hs), `screenGap` and `windowGap` |
| the layouts, or which of them Super+Space goes round | `MyLayouts.hs`, `choice` |
| the names or the number of workspaces | `MyWorkspaces.hs`, `myWorkspaces` |
| where a program opens, or that it floats | `MyManagement.hs`, `yours` |
| the scratchpads | `MyScratchpads.hs`, `pads` |
| the programs under Super+Ctrl+G | `MyPrograms.hs`, `programs` |
| the search engines | `MySearch.hs` |
| what starts with the desktop | `MyStartupApps.hs` |
| a prompt or a list of my own to choose from | `MyAsk.hs` has them, `MySearch.hs` is an example |
| borders and tabs | `MyDecorations.hs` |
| a key | [`~/.config/keys/own.toml`](ARCHITECTURE.md#your-own-apart-from-the-repo), which no update touches |
| something new | a [recipe](#recipes), or [a module of your own](#adding-a-thing) |

A change to the layouts gives every workspace the new ones, back in their first state. With a change anywhere else they stay
as they were.

## Adding a thing

It takes one file, and two lines in `xmonad.hs`. The file:

```haskell
-- | What it is for, in a sentence.
module Custom.MyClock (clockPart, showClock) where
import Custom.MyIsland (island)
import Custom.MyPart
import XMonad

clockPart :: Part
clockPart = (part "clock") {hears = [("_CLOCK", \_ -> showClock)]}

-- | Open the clock.
showClock :: X ()
showClock = island "clock"
```

The lines: `import Custom.MyClock (clockPart)`, and `clockPart` in the list `parts`. All fields of a part are optional:

| Field | When it runs |
| --- | --- |
| `starts` | xmonad has started, or started again |
| `changed` | after every change of windows, focus or layout. Read no files and start no programs here |
| `hears` | a program says `xmonad --send _NAME WORDS` |
| `happens` | any other event; rarely needed |
| `rules` | for new windows; a part higher in the list overrides those below |
| `binds` | its own keys, as in `XMonad.Util.EZConfig`. The list on Super+Shift+/ does not show them |
| `modes` | while a mode with its own keys is active (`XMonad.Hooks.Modal`) |

- **Keys** of a part that is only for you go into `binds`. Those of the desktop are in [keys/keys.toml](../keys/keys.toml), for every desktop, and call an action from a module.
  For a new module, export the action again from `Custom/MyKeys.hs`, which the written list of keys imports. After a change run `python3 keys/build`.
- **State that has to survive Super+Q and a crash** is an `ExtensionClass` with `extensionType = PersistentExtension`.
- **Layouts** are not parts: they are all in `myLayoutHook`. Each derives `Show` and `Read`, so that it can be saved. The picker on Super+Alt+Space
  shows those you add after ours, by the name each gives itself. Super+Space goes round the first three in `choice`.
- **A test** goes in `test/` if it needs no desktop, otherwise in `tests/check`.

## Recipes

[recipes](../xmonad/.config/xmonad/recipes) has what people like about xmonad-contrib and xmonad-extras and our config does not switch on. Each
file is one finished part or layout. Its first lines say what it does, the two lines that switch it on, and its keys, which no
key of the desktop uses. Copy the two lines, change what you like in the file, and press Super+Q.

| Recipe | |
| --- | --- |
| [Beside](../xmonad/.config/xmonad/recipes/Beside.hs) | a layout: one program keeps a column at the left |
| [Copies](../xmonad/.config/xmonad/recipes/Copies.hs) | one window on several workspaces |
| [Countdown](../xmonad/.config/xmonad/recipes/Countdown.hs) | a countdown, as an example of a timer |
| [Drawer](../xmonad/.config/xmonad/recipes/Drawer.hs) | scratchpads that exclude each other |
| [FloatNext](../xmonad/.config/xmonad/recipes/FloatNext.hs) | the next window floats |
| [Folded](../xmonad/.config/xmonad/recipes/Folded.hs) | a layout: the main window, the others folded beside it |
| [Grid](../xmonad/.config/xmonad/recipes/Grid.hs) | all windows in a grid (GridSelect) |
| [Jot](../xmonad/.config/xmonad/recipes/Jot.hs) | a prompt that writes tasks into an org file |
| [Lens](../xmonad/.config/xmonad/recipes/Lens.hs) | a layout: the window in use is larger (Magnifier) |
| [Morning](../xmonad/.config/xmonad/recipes/Morning.hs) | one key opens the programs of the day, each on its workspace |
| [Names](../xmonad/.config/xmonad/recipes/Names.hs) | a name beside the workspace's own |
| [Nudge](../xmonad/.config/xmonad/recipes/Nudge.hs) | a mode in which letters move the window |
| [Passwords](../xmonad/.config/xmonad/recipes/Passwords.hs) | a prompt for `pass` |
| [Patterns](../xmonad/.config/xmonad/recipes/Patterns.hs) | rules with regular expressions, from xmonad-extras |
| [PerPlace](../xmonad/.config/xmonad/recipes/PerPlace.hs) | other layouts on some workspaces |
| [Pockets](../xmonad/.config/xmonad/recipes/Pockets.hs) | three keys that hide and show any window |
| [Pointer](../xmonad/.config/xmonad/recipes/Pointer.hs) | the pointer goes to the window that gets the focus |
| [Projects](../xmonad/.config/xmonad/recipes/Projects.hs) | dynamic projects |
| [Snap](../xmonad/.config/xmonad/recipes/Snap.hs) | floating windows snap to each other |
| [Snippets](../xmonad/.config/xmonad/recipes/Snippets.hs) | types an address or the date for you |
| [Spiral](../xmonad/.config/xmonad/recipes/Spiral.hs) | a layout: a spiral |
| [Tags](../xmonad/.config/xmonad/recipes/Tags.hs) | marks windows and fetches them |
| [Topics](../xmonad/.config/xmonad/recipes/Topics.hs) | topic spaces |
| [Tree](../xmonad/.config/xmonad/recipes/Tree.hs) | a menu with branches (TreeSelect) |

`tests/check/w-recipes` compiles all of them, switches them on by those lines and presses their keys on Minato. Programs that a recipe
starts are stand-ins there, and so is `pass`.

## Haskell in your editor

`hie.yaml` tells a language server how to compile the config, so an editor shows a mistake while you write, the type of what the cursor is on, and
completes names from xmonad, xmonad-contrib, `lib` and `recipes`. The server has to be made with the very build of GHC 9.12.4 that
compiles the config, so Arch's package does not fit. The one from [GHCup](https://www.haskell.org/ghcup/) does, because `stack.yaml` names
that build. Give the version, or GHCup installs the older 2.14. It takes 2600 to 3100 MB in `~/.ghcup`:

```sh
ghcup install hls 2.15.0.0
```

On Arch for ARM and on x86_64 it read `xmonad.hs`, `lib` and `recipes` without an error, and reported a wrong type we had put in.

Run `./setup.sh xmonad` first, because the server reads the packages that step has built.

- **Neovim** from `./setup.sh demo` starts it by itself once `haskell-language-server-wrapper` is in your PATH (GHCup puts it into `~/.ghcup/bin`).
- **Any other editor** needs a client for language servers that runs `haskell-language-server-wrapper --lsp` in the folder with `hie.yaml`:
  the Haskell extension in VS Code, `lsp-mode` or Eglot in Emacs, Helix without any setup.

## When something is wrong

- **A mistake in the config.** Super+Q builds the config and runs the new program once with `--check`. If it does not compile, a
  notice says so with file and line. It also says so if a key is bound twice or cannot be parsed, or if two parts share a name or a message.
  The old xmonad keeps running. The full output is in `~/.local/share/xmonad/xmonad.errors`.
- **A part that fails while it runs.** What it was doing is undone and the other parts go on. The error is shown once and logged in
  `~/.local/state/xw/xmonad.log`.
- **xmonad crashes or is restarted.** Workspaces, layouts and their sizes, floating windows, tabs, scratchpads and minimised
  windows come back: the state is saved after every change, and Minato gives each window an identifier that stays the same.

Super+Q and `setup.sh` both build with the script `build`. The config has no cabal file, because `stack` would then build it
a second time, elsewhere.

## What the island is told

After every visible change xmonad writes one line of JSON to `$XDG_RUNTIME_DIR/xmonad/_DESK`.
Adding a field does not change the version. Removing one or changing its meaning does: raise
`deskVersion` in `Custom/MyDesk.hs`. `tests/check/w-xmonad` compares these tables with what is really written.

### desk

| | |
| --- | --- |
| `v` | the version, 1 |
| `since` | when this xmonad started, in milliseconds. What is sent to one that is just restarting is lost, so whoever sent it a setting sends it again when this changes |
| `screens` | the screens, in the order Minato names them |
| `focus` | the screen in use, counted from 0 |
| `layout` | the layout of the workspace in use |
| `mode` | the active key mode; absent if there is none |
| `ws` | the workspaces, in their order |
| `pads` | hidden scratchpad windows |
| `fronts` | the programs that were focused last |

### fronts

A program that reads the file late sees only the last state. This lists the programs that were focused in between, however briefly.
`watari/src/clipboard/front.rs` needs it, so that the clipboard history never keeps a copy from a program on the never-kept list.

| | |
| --- | --- |
| `n` | how many there have been, including the current one |
| `apps` | the last eight at most, the current one at the end; `""` for no window |

### screen

| | |
| --- | --- |
| `x` | its position, in logical pixels |
| `y` | |
| `w` | its size, in logical pixels |
| `h` | |
| `ws` | the workspace it shows, counted from 0 in `ws` |

### workspace

| | |
| --- | --- |
| `name` | its name in the config |
| `label` | the name you gave it; absent if none |
| `layout` | its layout |
| `numbers` | the layout's numbers, such as `main` and `share`; only for a layout that is wrapped in `numbered` (`Custom.MyNumbers`), which none of ours is |
| `wins` | its windows, the main one first |

### window

| | |
| --- | --- |
| `id` | its number, for `xmonad --send _NET_ACTIVE_WINDOW ID 2`. It changes when xmonad restarts |
| `app` | the program's app id |
| `title` | |
| `pid` | the program's process, if known |
| `shot` | Minato's identifier for the window, for capturing it |
| `x` | its position and size, now or when it was last visible; all four are absent before that. Of a floating window the size it really has, which its program may choose |
| `y` | |
| `w` | |
| `h` | |
| `focus` | it has the keyboard. This and the fields below are present only if true |
| `front` | it is the focused window of its workspace |
| `urgent` | it asked for attention |
| `min` | it is minimised |
| `float` | it floats |

## What programs can ask of it

`xmonad --send NAME WORDS`, from a script or the island:

| | |
| --- | --- |
| `_NET_ACTIVE_WINDOW ID 2` | focus that window, and restore it if it was minimised. Without the `2` it counts as the window's own wish: on a workspace out of sight it is only marked urgent |
| `_NET_CLOSE_WINDOW ID` | close it |
| `_NET_WM_DESKTOP ID N` | move it to workspace N, counted from 0 |
| `_NET_CURRENT_DESKTOP N` | show workspace N |
| `_NET_WM_STATE ID add _NET_WM_STATE_FULLSCREEN` | give that window the whole screen, as if its program had asked; `remove` puts it back where it was |
| `_XW_FOCUS toggle` | deep focus; also `in`, `out`, and `again` after its size was changed |
| `_XW_CALM on` | less motion: windows move without springs; `off` turns the springs on again |
| `XMONAD_COMMAND NAME WORDS` | anything in the list of Super+Alt+X; the names are in `Custom/MyCommands.hs` |
| `_ISLAND_RAIL 1` | the bar is at the side: reserve its room there; `0` at the top |
| `_ISLAND_POINTER` | load the pointer named in `~/.local/state/xw/pointer`, which `watari pointer` writes |
| `_ISLAND_ACCENT "#89b4fa #cba6f7"` | the focused window's border colours, a gradient from upper left to lower right; the first also colours the front tab and the letters of Super+G |
| `_CARRY_COVERED TOKEN` | the island covers the place where a dragged tile lands, so the two tiles can be swapped now |
| `_WATARI_SHOW niri` | show that desktop in a window; also `hyprland` |

Other messages are in each part's `hears`. xmonad writes to the island with `island "WORDS"` (open or do something)
and `tell "NAME" JSON` (a file it watches), both in `Custom.MyIsland`.

## Sharp on every screen

All sizes in the config are logical pixels. What xmonad draws itself, such as tabs, the letters
of Super+G and prompts, is rendered at the screen's own scale, 1.25 and 1.5 included, and again when the scale changes.
`tests/check/w-sharp` checks it, and `w-tabs` that both wear the accent in every theme and have round corners.
How round they are is in `Custom/MyDecorations.hs`: `myTabRadius`, and `cornerPx` for the letters.

## xmonad-contrib on Wayland

xmonad, xmonad-contrib and [xmonad-extras](https://github.com/xmonad/xmonad-extras) are the official ones, with our
[patches](../patches) for Wayland. "River" below means River's protocols, which Minato implements.

Every module that does something by itself was tried with four windows on Minato, without a screen, with key presses and pointer
movement where it needs them. Mail, man, pass and ssh were only opened and closed as prompts, because the programs they start were
not installed; Util.Replace had no other window manager to take over from; the brightness was that of a made-up screen. To run them
yourself: `tests/contrib/run Layouts`, and the same with Actions, Hooks, Asking, Placed, Rest, Extras and Heavy
([tests/contrib](../tests/contrib)). Each trial prints where the windows were before and after it.

Most of xmonad-extras is there to import. What needs more libraries is off until you turn it on: set its line in
[stack.yaml](../xmonad/.config/xmonad/stack.yaml) to `true` and press `Super+Q`. That file says what each costs.

<!-- Written by tests/contrib/modules from xmonad/modules.toml: change that file. -->

That is xmonad's own 8 modules, 332 of xmonad-contrib and 15 of xmonad-extras; the port adds 38. All of them compile, and 316 were run by
themselves on Minato, on 27 December 2026.

### Work

"Work" means that it did what its documentation says.

**xmonad**: Config, Core, Layout, Main, Operations, StackSet.

**Actions**: AfterDrag, BluetileCommands, Commands, ConstrainedResize, CopyWindow, CycleSelectedLayouts, CycleWS, CycleWorkspaceByScreen,
DwmPromote, DynamicProjects, DynamicWorkspaceGroups, DynamicWorkspaceOrder, DynamicWorkspaces, EasyMotion, FindEmptyWorkspace,
FlexibleManipulate, FlexibleResize, FloatKeys, FloatSnap, FocusNth, GroupNavigation, KeyRemap, LinkWorkspaces, MessageFeedback, Minimize,
MouseGestures, MouseResize, Navigation2D, NoBorders, OnScreen, PerLayoutKeys, PerWindowKeys, PerWorkspaceKeys, PhysicalScreens, Plane,
Prefix, Profiles, Promote, RepeatAction, RotSlaves, RotateSome, Search, ShowText, Sift, SinkAll, SpawnOn, SwapPromote, SwapWorkspaces,
TagWindows, TiledWindowDragging, ToggleFullFloat, UpdateFocus, UpdatePointer, Warp, WindowBringer, WindowGo, WindowMenu, WindowNavigation,
WithAll, Workscreen, WorkspaceCursors, WorkspaceNames.

**Config**: Azerty, Bepo, Bluetile, Desktop, Gnome, Kde, LXQt, Mate, Xfce.

**Hooks**: BorderPerWindow, CurrentWorkspaceOnTop, DebugEvents, DebugKeyEvents, DebugStack, DynamicBars, DynamicHooks, DynamicIcons,
DynamicLog, FadeInactive, FadeWindows, FloatNext, Focus, InsertPosition, ManageDebug, ManageDocks, ManageHelpers, Minimize, Modal,
OnPropertyChange, Place, PositionStoreHooks, RefocusLast, Rescreen, ScreenCorners, ShowWName, StatusBar, StatusBar.PP,
StatusBar.WorkspaceScreen, ToggleHook, UrgencyHook, WindowSwallowing, WorkspaceByPos, XPropManage.

**Layout**: Accordion, AutoMaster, AvoidFloats, BinaryColumn, BinarySpacePartition, BorderResize, BoringWindows, ButtonDecoration,
CenterMainFluid, CenteredIfSingle, CenteredMaster, Circle, CircleEx, Column, Columns, Combo, ComboP, Cross, Decoration, DecorationAddons,
DecorationEx, DecorationEx.Common, DecorationEx.DwmGeometry, DecorationEx.Engine, DecorationEx.Geometry, DecorationEx.LayoutModifier,
DecorationEx.TabbedGeometry, DecorationEx.TextEngine, DecorationEx.Widgets, DecorationMadness, Dishes, DragPane, DraggingVisualizer, Drawer,
Dwindle, DwmStyle, FixedAspectRatio, FixedColumn, FocusTracking, Fullscreen, Gaps, Grid, GridVariants, Groups, Groups.Examples,
Groups.Helpers, Groups.Wmii, Hidden, HintedGrid, HintedTile, IM, IfMax, ImageButtonDecoration, IndependentScreens, LayoutBuilder,
LayoutCombinators, LayoutHints, LayoutModifier, LayoutScreens, LimitWindows, MagicFocus, Magnifier, Master, Maximize, MessageControl,
Minimize, Monitor, Mosaic, MosaicAlt, MouseResizableTile, MultiColumns, MultiDishes, MultiToggle, MultiToggle.Instances, NoBorders,
NoFrillsDecoration, OnHost, OneBig, PerScreen, PerWorkspace, Reflect, Renamed, ResizableThreeColumns, ResizableTile, ResizeScreen, Roledex,
ShowWName, SideBorderDecoration, SimpleDecoration, Simplest, SortedLayout, Spacing, Spiral, Square, StackTile, StateFull, Stoppable,
SubLayouts, TabBarDecoration, Tabbed, TallMastersCombo, ThreeColumns, ToggleLayouts, TrackFloating, TwoPane, TwoPanePersistent, VoidBorders,
WindowArranger, WindowNavigation, WindowSwitcherDecoration, WorkspaceDir, ZoomRow.

**Prompt**: AppLauncher, AppendFile, ConfirmPrompt, DirExec, Directory, Email, FuzzyMatch, Input, Layout, Man, OrgMode, Pass, RunOrRaise,
Shell, Ssh, Theme, Window, Workspace, XMonad, Zsh.

**Util**: ActionCycle, ActionQueue, ClickableWorkspaces, CustomKeys, DebugWindow, DynamicScratchpads, EZConfig, ExclusiveScratchpads,
ExtensibleConf, ExtensibleState, Font, Loggers, Loggers.NamedScratchpad, NamedScratchpad, NamedWindows, Paste, PositionStore, Process,
PureX, Rectangle, RemoteWindows, Replace, Run, SessionStart, SpawnNamedPipe, SpawnOnce, StickyWindows, StringProp, Timer, Ungrab,
WindowProperties, WindowState, WorkspaceCompare.

**xmonad-extras**: Util.Brightness, Util.WindowPropertiesRE.

**The port's own**: Hooks.WindowEffects, River.

Tried only through the modules that use them: Hooks.DynamicProperty, Hooks.FloatConfigureReq, Layout.DecorationEx.Common,
Layout.DecorationEx.DwmGeometry, Layout.DecorationEx.Engine, Layout.DecorationEx.Geometry, Layout.DecorationEx.LayoutModifier,
Layout.DecorationEx.TabbedGeometry, Layout.DecorationEx.TextEngine, Layout.DecorationEx.Widgets, Layout.MultiToggle.TabBarDecoration,
Layout.Named, Prelude, Util.ExtensibleState, Util.Grab, Util.History, Util.Image, Util.Invisible, Util.Minimize, Util.Parser, Util.Stack,
Util.Themes, Util.TreeZipper, Util.Types, Util.XUtils, Config.Alt.Internal, Config.Alt.QQ, Config.Alt.Types.

One person's configs or drafts, which compile and were not run as a whole: Config.Arossato, Config.Dmwit, Config.Droundy, Config.Example,
Config.Monad, Config.Prime, Config.Saegesser, Config.Sjanssen, Config.Alt.Sample1.

Only text: Doc, Doc.Configuring, Doc.Developing, Doc.Extending.

### Work, with a difference

| Module | What is different |
| --- | --- |
| XMonad | Graphics.X11 isn't exported again, because there is no X11. The names of keys, buttons, colours and events that a config needs are there |
| ManageHook | A window has an app id in place of a class, so `className` and `resource` both give that. A property that only X11 has is empty, except those that the port keeps itself |
| Actions.CycleRecentWS | Without a modifier held it does one step |
| Actions.CycleWindows | Without a modifier held it does one step |
| Actions.DeManage | The window stays invisible, because nothing else shows it. On X11 it stayed where it was |
| Actions.GridSelect | xmonad goes on managing windows while it waits for the answer |
| Actions.Launcher | Needs the same extras as on X11, such as the calculator `calc` |
| Actions.MostRecentlyUsed | Without a modifier held it does one step |
| Actions.RandomBackground | Uses xterm's option -bg, which foot and Ghostty don't have |
| Actions.Repeatable | Without a modifier held it does one step |
| Actions.SimpleDate | xmonad draws it itself, without dzen2 |
| Actions.Submap | xmonad goes on managing windows while it waits. In `submap … >> next`, `next` may find other windows than there were before the key |
| Actions.TopicSpace | Several changes of workspace in one action are one entry in its history, because Minato gets only the result at the end |
| Actions.TreeSelect | xmonad goes on managing windows while it waits for the answer |
| Actions.UpKeys | A key has one binding, so it takes its keys over from the config: what the config does with one still runs on the press. `grabKeys` changes nothing |
| Hooks.EwmhDesktops | The messages work through `xmonad --send`, but X11's taskbars don't see the lists, which are files in $XDG_RUNTIME_DIR/xmonad. Wayland's get the windows from Minato, but not the workspaces |
| Hooks.Script | It is ~/.config/xmonad/hooks, or the folder that xmonad uses |
| Hooks.ServerMode | `serverModeEventHook` takes the number of a command, `serverModeEventHookCmd` its name, as on X11; send it with `xmonad --send XMONAD_COMMAND …`. The kit's config has its own commands under that name already |
| Hooks.WallpaperSetter | Runs `swaybg` |
| Hooks.WorkspaceHistory | Several changes of workspace in one action are one entry, because Minato gets only the result at the end |
| Layout.PositionStoreFloat | Needs Hooks.PositionStoreHooks, or all windows are 200 by 200 in one corner |
| Layout.SimpleFloat | A window keeps the position and size it had, because a Wayland window can't ask for a position |
| Layout.SimplestFloat | A window keeps the position and size it had, because a Wayland window can't ask for a position |
| Prompt | xmonad goes on managing windows while it waits for the answer |
| Prompt.Unicode | Needs the list of characters, as on X11. Runs `wl-copy` and `wtype` in place of `xsel` and `xdotool` |
| Util.Dmenu | Runs `wmenu`, and throws if that isn't installed |
| Util.Dzen | xmonad draws the text itself, without `dzen2`. Of `addArgs` it knows only the options that the module itself uses |
| Util.Hacks | `javaHack` works. The rest is for X11's trays and Steam, and does nothing |
| Util.NamedActions | `addDescrKeys` lets xmonad's default keys override those already in `keys`, as on X11, but not the ones you give it; `addDescrKeys'` does not |
| Util.Scratchpad | Uses xterm's option -name, which foot and Ghostty don't have. `scratchpadSpawnActionCustom "foot --app-id=scratchpad"` does without |
| Util.XSelection | Runs `wl-paste`, and is empty if that isn't installed |
| Actions.Eval | Off until `with_hint` is true in stack.yaml, which says what it costs; xmonad is then linked against the libraries in .stack-work, or the line would run in a second copy of itself |
| Actions.Volume | Runs `wpctl`: "Master", "Wave" and "PCM" all mean the speakers in use, "Capture" the microphone. `osdCat` needs X11's osd_cat |
| Config.Alt | Off until `with_hlist` is true in stack.yaml, which says what it costs |
| Config.Alt.Desktop | Off until `with_hlist` is true in stack.yaml, which says what it costs |
| Hooks.EvalServer | Off until `with_hint` is true in stack.yaml, which says what it costs; its socket is $XDG_RUNTIME_DIR/xmonad/eval-NUMBER, for you alone, in place of a port that every user can reach |
| Prompt.Eval | Off until `with_hint` is true in stack.yaml, which says what it costs |
| Prompt.MPD | Off until `with_mpd` is true in stack.yaml, which says what it costs |

### Do nothing

| Module | Why |
| --- | --- |
| Hooks.Qubes | Qubes marks its windows with an X11 property. The module prints a warning once |
| Hooks.SetWMName | Java looks for the name on X11 only. The name can be set and read |
| Hooks.TaffybarPagerHints | Taffybar reads that from X11 |
| Util.Cursor | There is no root window to set a cursor on. Use `XMonad.River.setCursorTheme` |
| Util.NoTaskbar | Wayland has no way to do that. The module prints a warning once |
| Actions.Invert | It asks picom, which only runs on X11. The module prints a warning once |
| Hooks.PerWindowKbdLayout | It reads and sets the layout with X11's own requests. The module prints a warning once |

<!-- Until here. -->

### Bugs in the port that this found, all fixed

| Bug | Fix |
| --- | --- |
| Dragging a tiled window past its own edge ended the connection, and with it the desktop | sizes are at least 1 |
| xmonad's own bindings caught the keys it sent (`KeyRemap` ran through its whole table), and a long `Paste` lost its end | bindings are off until River has read the keys, and at most 100 are sent at a time |
| Cycling with a held modifier went on after a quick tap | the modifier's state is checked, and cycling ends if it is already up |
| `UpKeys` ran the config's binding as well as its own | each key has one binding now, for the press and the release |
| Decoration bars stayed behind when only their window moved | they move with it |
| `TiledWindowDragging` always found the dragged window under the pointer | that window is ignored |
| Windows lost their place over a restart, because River gave them new numbers | they are matched by River's permanent identifier |
