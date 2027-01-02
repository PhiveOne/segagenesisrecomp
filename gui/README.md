# NativeMD

Turns Mega Drive / Genesis games into native Windows programs. Drop a game on the window and get a folder with a port that runs by itself: what
segagenesisrecomp (the folder above) does, in one program with PortBox's looks.

`NativeMD.exe` is all there is. It needs no Python, CMake, GCC or SDL, installs nothing and downloads nothing. Copy it anywhere.

- [What it does](#what-it-does)
- [Using it](#using-it)
- [Settings](#settings)
- [Logs](#logs)
- [Limitations](#limitations)
- [How it works](#how-it-works), [Building it](#building-it), [License](#license)

## What it does

- Recompiles a single game, several at once, or a whole folder with its subfolders.
- Reads `.bin`, `.md`, `.gen` and `.smd` cartridge images, loose or in `.zip` archives. An archive may hold several games.
- Reads the cartridge's header and builds the port with the engine that suits the game. What there is no engine for is refused by name.
- Makes several games at the same time: as many as the PC can take, or fewer if you like.
- Finds a game's code in one of two ways, *Default* or *Thorough* (see [Code discovery](#code-discovery)).
- Shows each running game's step, percentage and time, and the queue behind them. You can stop one game or all, go on, retry and take games out.
- Never overwrites a port: a game whose folder exists is listed as *Exists* and left alone.
- Plays each port before saving it and compares it with the interpreters. A port that differs or stops is saved and marked *Check*, with the reason.
- Saves only what the port needs to run. The compiler's files are removed.

On the PC this was written on (24 cores, 32 threads), 142 games took 33 minutes with *Default* and 56 minutes with *Thorough*, eight at a time. One game by itself
takes 20 to 60 seconds.

## Using it

1. Drop games or a folder on the window or on the program's icon, or use **+** and the folder button.
2. The first time, choose where finished ports go.
3. When a game is *Done*, its row has buttons to play it and to open its folder.

A finished port is a folder named after the ROM:

```text
Ports\Sonic The Hedgehog (World)\
    GenesisPort.exe    the game as a native program
    rom.bin            the image: graphics and data the program reads
```

Playing it adds its settings, saves, states, cheats and logs beside the program. The folder can be moved or copied to another PC as it is.

To make a port again, move or delete its folder first. Keep what you saved if you have played it. Battery saves and cheats carry over;
save states load only in the program that made them.

To use the ports in PortBox, add the ports folder to it. PortBox knows Genesis ports by the name `GenesisPort.exe`.

## Settings

There are two different `settings.ini` files.

**Beside `NativeMD.exe`: NativeMD's own.** Written once something is chosen. Change it in the Settings tab or by hand; edits count within
about a second, also while the window is open.

| Section | Key | Meaning |
|---|---|---|
| `[discovery]` | `search` | `Default` or `Thorough`: how a game's code is found |
| `[ports]` | `folder` | Where ports go: a full path, or one from the program's folder. Empty: ask when games are added |
| `[ports]` | `name_program_after_game` | `0` gives `GenesisPort.exe`, `1` gives `Columns.exe`, which PortBox does not take for a Genesis port |
| `[games]` | `subfolders` | `1` also takes games from subfolders |
| `[games]` | `play_seconds` | How much of a game is played to find its code, 5 to 300 (60). Only in this file, not in the Settings tab |
| `[games]` | `games_at_once` | Games made at the same time. `0`: as many as this PC can take, which is also the most |
| `[appearance]` | `theme` | PortBox, Obsidian, Cobalt, Emerald, Amber, Crimson, Gold or Silver |

### Code discovery

The first setting in the Settings tab. It decides how much of a game becomes functions of its own. The rest runs in *general steps*, one compiled
function for each of the processor's instructions, which are in every port. So a port is 100 % native either way.

| Setting | How code is found |
|---|---|
| *Default* | From the cartridge's vectors through branches, calls and jump tables, and what a test play ran (four routes of `play_seconds` each), up to four times over |
| *Thorough* | That, and a search of the whole image: tables of addresses, routines behind routines, calls from code not reached yet, and what looks like code |

142 games made both ways, then played for 60 seconds on input that neither was made from:

| | Default | Thorough |
|---|---|---|
| Native, every game | 100 % | 100 % |
| Same picture, sound and memory as the interpreters | all 142 | all 142 |
| In functions of its own, half of the games | 99.99 % or more | 99.99 % or more |
| In functions of its own, lowest | Sonic Compilation 13 %, Sparkster 20 % | the same, Sparkster 22 % |
| Size of the program | 26 MB, up to 34 | 29 MB, up to 61 |
| Time for one game, eight at a time | 110 s | 190 s |

*Default* finds nearly everything, as it learns from the test play. *Thorough* helps in places no test play reached, at the price of time and size. Both are equally exact.

A change counts for the games started after it. To make an existing port the other way, move its folder first.

### Games at once

NativeMD looks at the PC when it starts: the processor's threads and the memory. A game runs up to four programs at a time by itself, so the most
games is a quarter of the threads (8 on a PC with 32), or less where memory is short. That is used until you choose fewer with the *Games at once*
slider; with the slider at its end, `settings.ini` says `0`, so a copy on another PC uses that PC's own limit. A change counts at once; if you
choose fewer, the games already running are finished first. The work runs at a low priority, so the PC stays usable.

**Beside each `GenesisPort.exe`: that game's.** Written by the port. Edit it with the game closed. To open a console window with the port's
messages beside the game, put this in it (make the file if it is not there yet):

```ini
[console_window]
show = 1
```

## Logs

**A port** prints its messages only to its console window (above); PortBox keeps them in a log of its own. In its `logs` folder it keeps a recording
of the last play, for reporting a fault.

**NativeMD** writes `NativeMD.log` beside itself: what was added, how many games wait, when each began and what became of it, and what you
stopped or took out. It holds the last run only and is started afresh each time. When a game fails, its row says why too; hold the mouse
over the row for the whole message. The logs of the steps are in a temporary folder while NativeMD is open, one for each game being made:

```text
%TEMP%\NativeMD-<number>\work1\
```

After a failure or a stop the folder stays until another game is started in it or NativeMD closes, so **copy it before doing either**. After a
game that worked it is removed at once.

## Limitations

**Games**

- **Not supported:** images over 4 MB (Super Street Fighter II), 32X, Mega-CD, Pico and Master System. They are refused by name.
- **PAL games run at 60 Hz**, so faster than on a European console. Their row says PAL.
- **Save chips:** battery RAM and Sega's 24C01 chip (Monster World III) are kept. Cartridges with other makers' chips (NBA Jam, Mega Man: The Wily Wars) may
  forget their saves or stop.
- **Some games run in general steps alone**: those that switch between tasks in ways recompiled functions cannot follow, such as Darius II, Kid Chameleon,
  Wonder Boy III and Monster World III. They are 100 % native too, only a little slower.

**Archives**

- **Only `.zip`.** `.7z`, `.rar` and others are not read; unpack them first.
- ZIPs with a password, and ZIPs inside a ZIP, are not read.

**Ports**

- "Native" counts the 68000 and the Z80.
- The check covers four minutes of scripted play. It does not prove that a whole game works.
- Two ROMs with the same file name get the same folder, so the second is listed as *Exists* even if it is another game.

**The program**

- 64-bit Windows 10 or later. It has been run on Windows 11, and not yet on a PC without developer tools.
- About 125 MB is unpacked to the temporary folder while it works.

## How it works

The fork's recompiler (`genesis.exe`) follows the 68000 code and writes C; GCC compiles it and links it with the engine. The new port then plays
four scripted routes, and code it met without a function is added. It is linked a second time with the engine that runs general steps alone, which
follows any trick a game plays with its stack and interrupts: if the game gets further there, that one becomes the port. Last, the same
routes with the plain interpreters must give the same pictures, sound and memory.

The code is all segagenesisrecomp's: an improvement to its search, steps or engine is made there, and comes here with `build-release.bat toolkit`.
`GENESIS_STEPS=0` in the environment puts a port on the interpreters instead, to compare.

The program carries `assets/toolkit.zip` (26 MB): the recompiler, the engine and SDL3 compiled beforehand, and the parts of MinGW-w64 GCC that
compile and link a port. It is unpacked to `%TEMP%\NativeMD-<number>` when the first game starts and removed when the window closes; one left by a
crash is removed at the next start. Nothing else on the PC is used, whatever is installed.

## Building it

`build-release.bat` (Rust, MSVC toolchain). After a change to the fork's `runner` or `recompiler`: `build-release.bat toolkit`, which
also needs what the fork needs, and SDL3 3.4.20's source archive in `.build` (`tools/make_toolkit.py --help`). That step only reads the fork.

- `src/pipeline.rs` one game to a port; `src/roms.rs` finding and reading games; `src/queue.rs` the queue's threads; `src/machine.rs` what the
  PC has and how many games it can take; `src/saved.rs` settings.ini
- `src/main.rs` the window; `src/theme.rs`, `src/gfx.rs` from PortBox
- `runtime/console_window.c` the one part of a port that is not the fork's: its console window setting
- `tools/unseen.py` plays finished ports on input they were not made from; `tools/same_project.py` holds our project files against the drop tool's
- `cargo test --release` for the quick tests. With real games:
  `NM_ROMS="a.md;folder" NM_OUT=out cargo test --release -- --ignored --nocapture real_games`
- `PLAN.md` the goal, requirements and what was found on the way; `STATUS.md` where the work stands

## License

The source in this `gui` folder is a program of its own: the window is PortBox's, GPL-3.0-or-later (`LICENSE`), unlike the rest of this repository.
None of the recompiler's or engine's source is in it. A built `NativeMD.exe` is another matter. Inside are segagenesisrecomp's parts (PolyForm Noncommercial and others; see
`licenses/segagenesisrecomp-THIRD_PARTY.md`), SDL3 (Zlib), GCC, binutils and MinGW-w64, and Google's Material Icons (Apache-2.0); see
`licenses/`. PolyForm Noncommercial and GPL-3.0 cannot be combined in something handed on, so a built `NativeMD.exe` and the ports it makes are for
personal use only: do not hand them on. A port contains the game.
