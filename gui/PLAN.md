# NativeMD: plan

## Goal

Turn the `segagenesisrecomp` recompiler (the folder above) into a simple, portable Windows program: drop a Mega Drive /
Genesis ROM on it, get a Windows program of that game.

## Requirements

- One program with nothing to install; the program and its ports are both portable. Ports link everything statically.
- It detects the ROM and uses the right engine: `src/roms.rs` reads the cartridge, and the two engine builds are chosen by the game.
- The engine is not copied into this folder: `tools/make_toolkit.py` compiles it from the folder above. Improvements in discovery and bug fixes are made there.
- Two code discoveries, in Settings above the ports folder: `[discovery] search = default / thorough`.

## Caveats

- **The fork had only one search.** *Thorough* had to be written, in the recompiler.
- **A wrong guess is not free here**: a guessed address becomes a C function, and one inside another function splits it.
- **"Compare with the interpreter" means less here.** `GENESIS_STEPS=0` only replaces the general steps. The recompiled functions can only be held against
  the interpreter-only build (LLE), which takes its interrupts at other moments: to be measured before it is used as a check.
- **Some games must be built interpreter-only** (Darius II and DJ Boy were known, more were found), so the engine is needed in two builds.
- **One game needs work RAM its boot ROM would leave** (Earth Defense).
- **A port asks for its ROM** when started without one. `rom.bin` is beside it, so it should start by itself.
- **The engine opens files in Windows' old code page**: folder names outside it would fail.
- **Save states load only in the program that made them**: making a game again gives up its states.
- **No Python is needed**: the recompiler is a C program. (The fork's drop tool is Python, so its project writer is rewritten in Rust.)
- **Not supported by the engine**: images over 4 MB (Super Street Fighter II's mapper), 32X, Mega-CD, Master System, Pico.

## How a port is made

1. `src/roms.rs` reads the image (`.bin`, `.md`, `.gen`, `.smd`, or a ZIP): header, region, save RAM, checksum.
2. `genesis.exe`, the recompiler, finds the code from the vectors and writes C. *Thorough* adds its search of the whole image.
3. GCC compiles that; it is linked with the engine, which the toolkit holds compiled.
4. The port plays four scripted routes. Code it ran without a function for it is added, and the game is made again, up to four times.
5. The same files are linked with the interpreter-only engine and play the same routes. If the port does not get on where that one does, the
   interpreter-only one becomes the port (every instruction still runs compiled, in general steps).
6. The routes again with the general steps switched off (`GENESIS_STEPS=0`): picture, sound, memory must be the same.
7. `GenesisPort.exe` and `rom.bin` are saved.

## Work list

1. Engine and recompiler in the fork: thorough search, learning, faults. 2. `tools/make_toolkit.py`. 3. `src/`: detection, pipeline, queue, settings.
4. Ports of the test ROMs, both searches. 5. Awkward folders, clean PATH, stop, queue, window. 6. The fork's tests and documents. 7. Documents here.

See `STATUS.md` for where it stands.

## Found on the way

All in the fork, and described in its `LOCAL_CHANGES.md` (2027-01-01):

- **What a main loop ran was never reported** if it did not return, so Sparkster, Phantasy Star IV and others learned nothing: 6 to 25 % of their code
  had functions, about 100 % since.
- **Step 5 found games that stopped as recompiled functions**: Sparkster, Gynoug, Bio Hazard Battle, Splatterhouse 2 and 3, Thunder Force IV, Sonic Spinball and
  more. Their causes are fixed in the engine.
- **Equal to the interpreters is not enough.** Five games stood still in both engines alike: Slime World (black: the video chip's DMA length must end at 0), Monster
  World III (its save chip was missing), Bare Knuckle II (wrong console region), Wonder Boy III and Kid Chameleon (the interpreter-only build restarted them).
  All fixed. A port whose picture hardly changes in any test play is marked *Check* since.
- **A controller connected to the PC reached the test plays** and opened the pause menu. Scripted runs take none now.
- **A port started without a ROM** now plays the `rom.bin` beside it, and works in folders named in any language.
- The resource with the program's manifest could not be built in a folder with a space or parentheses in its name.

## Results

2027-01-01: 142 games, each made with both searches; 284 ports, every one 100 % native on both processors. None is marked *Check*.

| | Default | Thorough |
|---|---|---|
| Time, eight games at a time | 33 min | 56 min |
| In functions of their own, on the test play: mean; half of the games | 97.6 %; 99.99 % or more | 97.6 %; 99.99 % or more |
| The same on other input | 95.8 %; 99.99 % or more | 96.1 %; 99.99 % or more |
| Built interpreter-only, by the list or chosen by step 5 | 10 | 10 |

Lowest on the test play: Sonic Compilation 13 %, Sparkster 20 % (22 % thorough), Slime World 74 %. The rest of them runs in general steps.

After the last engine change (routines that release their caller's frame) only the 38 games with such an instruction, or newly listed, were made again. The others
have the same code as before it.

Also checked: made with only System32 on the PATH, a %TEMP% and a ports folder with spaces, accents and parentheses; stopping one game, all, and in the middle of compiling and playing (nothing
left behind); `NativeMD.exe` itself with a game dropped on it; the finished port started by itself from another folder; its console window setting.

## Checks

| Check | Result |
|---|---|
| Learning routes | 142 games, both searches, four routes of 60 seconds: picture, sound and memory the same as the interpreters |
| Routes not used for learning | All 284 ports, one route of 60 seconds: the same, 100 % native (`tools/unseen.py`). None stands still |
| With nothing learned | The interpreter-only engine, which has no functions at all, is played for every game: 100 % native |
| The engine before and after the changes | 20 games: 15 the same, 5 better, none worse |
| The recompiler's own tests | The 6 pass, one of them new |
| Not checked | Every game of a collection (Sonic Compilation was played only where the routes lead); long play by hand |
