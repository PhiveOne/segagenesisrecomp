# Known issues

A working log of bugs under investigation, kept so another model or session can pick one up where the last left off.
Each entry has the symptom, how to reproduce it, what has been found or ruled out, the current state, and what to do
next. When an issue is fixed and the user has confirmed it in the running game, mark it resolved and point to its
`LOCAL_CHANGES.md` entry.

No ROMs, saves, states or logs go in here; refer to them by where they live on this machine.

## Open

### SDL3 runner (2026-12-24): owner playtest pending; Android, MSVC and release packaging not moved

- **What changed:** the runner moved from SDL2 to SDL3 with the recomp family's rendering standard
  (C:\agent\SDL3_UPGRADE.md): Vulkan first, Direct3D 12 next, SDL's default last; the GPU row on the F10 card;
  Graphics > Shader and Shader settings; toasts and the hold bar per C:\agent\RUNNER_MENUS.md section 1;
  Ctrl + arrow moves the performance overlay. `LOCAL_CHANGES.md` has the record.
- **Checked here (Linux, Mesa lavapipe/llvmpipe, Aero Blasters):** the framebuffer hashes of frames 300/600/900/1200
  match the SDL2 build exactly; Vulkan renderer with the shader (CRT scanlines seen), the menus, mouse picking in the
  menu, the toast and hold bar, Ctrl+arrow, the resolution-scale OpenGL path (HD_GPU active, same hashes), the
  software path the refine run uses, and the sound (same length and level as SDL2 through the disk driver). The
  Windows runner compiles and links against MinGW SDL3 (imports SDL3.dll). Not yet run on Windows.
- **To do by the owner:** run UPDATE_RUNNERS.bat (it moves each port's CMakeLists.txt to SDL3 first, keeping the
  SDL2 one as CMakeLists.sdl2.txt), then play: picture (log line `[VIDEO] renderer name=vulkan`), sound,
  controller, pacing, fullscreen (borderless and exclusive), the Shader rows, toasts, Ctrl+arrows.
- **Not moved (no Windows port uses them):** the Android build (`cmake/GenesisRecompAndroid.cmake` and the Java
  activity still use the SDL2 sources in `external/SDL2`); the legacy MSVC title build (the VC SDL2 package in
  `runner/external/SDL2`); release packaging expects SDL3.dll from an MSYS2 `mingw-w64-x86_64-SDL3` install
  (`tools/package_title.py`), not from `.local/sdl3`. The engine's unit tests were moved to SDL3
  (`tests/`, through `runner/sdl_compat3.h`) and compile, but were not run here.
- **Shader note:** the game picture is a sub-rectangle of a 512x480 texture, so the shader's vignette is centred on
  the texture rather than the picture (the other effects work per texel and are unaffected).

### Ecco: The Tides of Time (USA): freeze and corrupt tiles in the 3D ring stage — fixed (2026-12-26), owner playtest pending

- **Symptom:** in the stage behind a teleport ring (rings to swim through, seen from behind Ecco), the picture filled
  with wrong tiles at the first ring and the game stopped.
- **Cause:** the stage's H-int handler runs from work RAM and splits the picture with two interrupts. The first keeps A0
  and the return address from its frame, and returns to a `BRA *` at `$0D8814`; the second writes a VDP register list
  through A0 and puts both back. The runner did not follow the changed return address and carried A0 into the main
  program, so that wrote through a wrong pointer and the second handler sent the VDP whatever A0 pointed at.
- **How it was checked:** the owner's recorded pads stop the old build at frame 7440 and not the new one. Three further
  scripts play 6000 frames on: rings, shells, above and below the surface, and the next area.
- **Not an error as far as known:** one row of the water surface shows at the split (row 89). The game asks for line `$59`
  and the VDP register changes after that line, as the H-int timing says it should. Not compared with hardware.
- **State:** see the `LOCAL_CHANGES.md` entry "Fixed: Ecco: The Tides of Time froze in the ring stage". Move to Resolved
  when the owner confirms it.
- **Seen on the way, not looked into:** the interpreter-only (LLE) test build of this game goes black after the second
  title of the attract loop, where the native port shows the prologue. No port is built that way.
- **Test runs without a window still read a connected controller** and take other paths. Set
  `SDL_GAMECONTROLLER_IGNORE_DEVICES_EXCEPT=0x0001/0x0001` and turn the SDL joystick drivers off for them.

### Ecco the Dolphin (USA, Europe, Korea): controls erratic — fixed (2026-12-26), owner playtest pending

- **Symptom:** the port in `.local/ports/Ecco-the-Dolphin-USA-Europe-Korea` started, but Ecco swam about on his own and
  the pad worked only now and then, on keyboard and controller alike.
- **Not the input code:** the pads recorded in the owner's session replay are clean, and the pad port reads correctly.
- **Cause 1:** pressing START in the attract demo calls the game's C `longjmp` (`$002790`, from `$04BC16`): MOVEM.L
  reloads A7, then RTS. Native code returned to the caller of `longjmp` instead of to the `setjmp` (`$0467BC`), so the
  demo was never ended: `$FFB5F6` (demo running) stayed 1 and the autopilot kept steering.
- **Cause 2 (hidden behind it):** the divide helper `$0010AC` returns with MOVEA.L (A7)+,A0 and JMP (A0). That was run as
  a tail call, and a stale return address in a local variable made its caller's RTS skip one native caller too many;
  the continued main program then lost its place when LEFT was pressed.
- **How it was checked:** the owner's recorded pads played on the fixed native build and on an LLE (interpreter-only)
  build, with work RAM logged every frame: `$FFB5F6`, `$FFA61C`, `$FFA624` and the pad byte `$FFDB55` change at the same
  frames to within a few; pictures match. The old build kept `$FFB5F6` at 1.
- **State:** fixed in the runner and the recompiler, see the `LOCAL_CHANGES.md` entry "Fixed: Ecco the Dolphin's
  controls were erratic". Move to Resolved when the owner confirms it.
- **Ecco: The Tides of Time (USA):** its port stayed black after START on the title; cause 2 again, not `longjmp` (the
  same code is at `$0EB994`, but no run reached it). Port rebuilt (2026-12-26) and plays like the LLE build in two
  scripted runs, one of them leaving the attract demo. Owner playtest pending as well.

### Dynamite Headdy (USA, Europe): froze on the TREASURE logo — fixed (2026-12-25), owner playtest pending

- **Symptom:** the drag-and-drop port in `.local/ports/Dynamite-Headdy-USA-Europe` (CRC32 `3DFEEB77`) showed SEGA,
  then TREASURE without its spinning cube, and stayed there; watchdog crash at frame 1270.
- **Cause:** `m68k_interp_run_ram_handler` found a work-RAM routine's own return by counting JSR against RTS. The
  cube's polygon filler (copied from ROM `$059752` to `$FF5000`) pushes two return addresses with PEA (`$FF5344`,
  `$FF535E`) and takes them with RTS, so the run ended two calls deep and the native caller `$0596AA` popped the
  leftovers (`$FF5326`, `$FF513C`) as D6/A4/A5.
- **Only refined builds froze:** the refine pass compiles `$0590FE` and its callees, which makes the call into RAM
  come from native code. With `--no-refine` or LLE the whole chain stays in the interpreter's framed run, which
  already goes by stack position.
- **Corrections to the earlier notes here:** D7 = `$7FF9xxxx` was not corruption (DBRA uses the low word only, and
  the good build has the same high word). The Mazin Saga runner fix did not cure this.
- **State:** fixed in the runner, see the `LOCAL_CHANGES.md` entry "Fixed: Dynamite Headdy froze on the TREASURE
  logo". Scripted run of the rebuilt port: cube, title, opening demo and the first stage. Its `GenesisPort.exe` is
  replaced. Move to Resolved when the owner confirms it.
- **Same pattern, not changed:** `m68k_interp_run_handler` (interpreted interrupt handlers) still counts JSR/RTS and
  would miss its RTE after a PEA/RTS pair. No game is known to hit it.

## Resolved

### Daimakaimura (Japan): music and sound effects got worse the longer you played

- Fixed: the runner kept the Z80's vblank interrupt pending until it was taken; hardware holds it for one scanline. The
  sound driver, busy for about a frame in its handler, took it late and lost 2 bytes of stack a frame, down through its
  own variables. Confirmed by the user in the running game (2026-12-26). See the `LOCAL_CHANGES.md` entry "Fixed:
  Daimakaimura's sound got worse over time". Other ports pick this up when rebuilt; eight of 43 checked change slightly
  (listed there).

### Mazin Saga (Japan, Korea): black screen at startup

- Fixed: the game runs its logic in the V-int handler, which lowers its own mask with a pushed frame and an RTE; the
  runner took that RTE for the handler's exit and restarted the main program every frame. Four further runner faults
  behind it are fixed too; confirmed by the user in the running game (2026-12-25). See the `LOCAL_CHANGES.md` entry
  "Fixed: Mazin Saga (Japan, Korea) stayed black". Other ports pick this up when rebuilt. Of 18 other games checked,
  17 gave identical screenshots; Gunstar Heroes' stage load is no longer cut short (closer to its LLE build) and is
  worth a playtest once rebuilt.

### Sonic The Hedgehog (USA, Europe): SEGA voice sounded static

- Fixed: the end-of-frame forced V-int no longer runs a nested V-int while the long SEGA V-int handler is parked;
  confirmed by the user in the running game (2026-12-20). See the `LOCAL_CHANGES.md` entry "Fixed: Sonic 1's
  SEGA voice sounded static".

### Earth Defense (USA, Asia) (Unl): title froze on the ship picture, START did nothing

- Fixed by seeding the work RAM its Realtec boot block leaves behind; confirmed by the user in the running game
  (2026-12-20). See the `LOCAL_CHANGES.md` entry "Fixed: Earth Defense (Unl) froze on its intro". Commit 08f876a,
  pushed.

### Double Dragon II - The Revenge (Japan) (En): did not boot, then black screen after START

- Fixed with a timed status H-blank flag; confirmed by the user in the running game (2026-12-20). See the
  `LOCAL_CHANGES.md` entry "Fixed: Double Dragon II (Japan) did not boot, then went black after START". The other
  ports have not been re-checked against this change; see "Timed H-blank flag" under Open. Commit 60f108c,
  pushed.

### Alien Storm (World): black screen at startup

- Fixed: `recomp_resolve_ram_trampoline` (`runner/glue.c`) counts a leading JSR in a RAM routine as a trampoline
  only when an RTS follows it, so the V-int's DMA routine at `$FFC900` runs its DMA instead of jumping to
  `$1F0E`. The fix was lost when local work moved to upstream (2157bc4) and restored in 23b7559; confirmed by the
  user in the running game (2026-12-22). See the `LOCAL_CHANGES.md` entry "Restored: two snapshot fixes lost when
  local work moved to upstream". Other ports built since 2157bc4 that call RAM routines starting with a JSR need
  a rebuild to pick this up.

### Devil Crash MD (Japan): black screen after the SEGA logo

- Fixed: the generator calls `genesis_continue_after_call` at rewritten-return sites and `m68k_interp` orders stack
  addresses with `sp_order` (an empty stack counts as `$1000000`), so the `$9A2C` text printer's string-past-the-BSR
  overwrite no longer ends the main program and the SSP-0 game keeps a sane A7; confirmed by the user in the running
  game (2026-12-22). See the `LOCAL_CHANGES.md` entry "Fixed: Devil Crash MD (Japan) black after the SEGA logo;
  returns past inline data, stacks at the top of memory". Commit 8c5e9af, pushed; other ports pick this up only when
  regenerated (`cmake --build` in the port's `b`).

### Snapshot fixes lost in the carry-over to upstream (audit, 2026-12-20)

- Resolved (2026-12-22): the carry-over (2157bc4) had dropped two local fixes; both are restored —
  `GameSpec.force_interp` (Darius II / DJ Boy run as interpreter-only LLE builds, reaching zone A gameplay and
  round 1) and the RAM JSR trampoline guard (Alien Storm, confirmed in the running game 2026-12-22). The remaining
  named symbols (`genesis_sr_changed`, `g_m68ki_rte_any_level`, `s_native_slot`, nested interrupts, preempted-job
  resume) were covered by later upstream work or not reproducing. See the `LOCAL_CHANGES.md` entry "Restored: two
  snapshot fixes lost when local work moved to upstream". Not audited: the snapshot's
  `external/m68k-recomp-core` changes beyond those symbols.

### Double Dragon V (USA): no text on the title screen

- Fixed: `machine_run_frame_ex` (`runner/video/genesis_machine.c`) now runs 112 cycles into the first vblank line
  before delivering the V-int, so the reveal loop's two-word DMA command at `$3A0BC` completes with the DMA bit and
  the sprite table uploads; confirmed by the user in the running game (2026-12-22). See the `LOCAL_CHANGES.md` entry
  "Fixed: Double Dragon V (USA) title text missing; V-int 112 cycles into the first vblank line". Commit 4be38f7,
  pushed; other ports pick this up when rebuilt.

### Timed H-blank flag: other ports not re-checked (2026-12-20)

- Closed as resolved (2026-12-22): the timed status H-blank flag (60f108c) stands as shipped; the outstanding
  screenshot re-check of the other ports is closed per the user. The one known H-blank poller, Sonic 1's SEGA chant,
  was already confirmed by the user in the running game (2026-12-20). Reopen here if a port that polls the H-blank
  bit misbehaves.
