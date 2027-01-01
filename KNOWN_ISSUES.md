# Known issues

A working log of bugs under investigation, kept so another model or session can pick one up where the last left off.
Each entry has the symptom, how to reproduce it, what has been found or ruled out, the current state, and what to do
next. When an issue is fixed and the user has confirmed it in the running game, mark it resolved and point to its
`LOCAL_CHANGES.md` entry.

No ROMs, saves, states or logs go in here; refer to them by where they live on this machine.

## Open

### Shining Force II stopped on one input route (31 Dec 2026): fixed 1 Jan 2027, owner playtest pending

- **Was:** the watchdog ended the game at frame 1456 of a scripted run with varied buttons (the "long" route of
  `.local/steps-checks/cmp.py`), and around frame 1419 once more of the game was recompiled.
- **Two causes:** RTR was compiled as RTE, and the V-int handler leaves the interrupt for good when START is pressed
  in an opening scene. See "ways of returning that recompiled code did not follow" in `LOCAL_CHANGES.md`.
- **Checked:** the long route runs to its end (3,170 frames), as it does in the interpreter-only build.

### Games that stopped or went black as recompiled functions: fixed 1 Jan 2027, owner playtest pending

- **Was:** Splatterhouse 2 and 3, Heavy Unit, Beyond Oasis, Aladdin, Landstalker, Earthworm Jim, Thunder Force IV and Sonic Spinball stopped, froze or lost
  code at some point, mostly until refine had found the routine concerned. Stormlord's title could hang. Raiden Trad ended after a pause of 20 seconds.
  Slime World stayed black, Monster World III did not leave its title, Bare Knuckle II (Japan, Europe) refused the console, and Wonder Boy III and Kid Chameleon
  went black in the interpreter-only build.
- **Checked:** by script only, without a window: how far each gets, against the interpreter-only build. Causes in `LOCAL_CHANGES.md` (2027-01-01).
- Finished ports get this from being made again. Updating the runner alone is not enough where the generated code changed (RTR, `LEA d(SP),SP`).

### Compiled steps (31 Dec 2026): owner playtest pending

- Checked without a window only: 14 games, two routes each, and save and load in five. See `LOCAL_CHANGES.md`.

### Sonic 2 did not close once when its window was closed by a test (28 Dec 2026): not reproduced

- One windowed start of Sonic The Hedgehog 2 (World) did not end 6 seconds after the close message and was stopped; it had
  printed no performance summary. Its log was not kept, so it is not known whether the window was up yet. 24 more starts of
  it, and 24 of Aero Blasters, closed within 0.3 seconds. If a port ever stays open after closing, keep its console.log.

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

## Resolved

### Reset game crashed when a V-int handler was waiting at a frame (28 Dec 2026): fixed

- **Symptom:** ESC > Reset game in Aero Blasters (Japan) closes the game with "instruction watchdog: 20000000 native
  insns without yielding", frame 0, A7=$000008. The owner's log of 28 Dec; the same report of 25 Dec is in the port's
  `last_error.log`, so it is older than the current build.
- **Cause:** a V-int handler that runs past a frame waits on its own fiber (`svc_slice_check`). A snapshot is never taken
  then, but one could be loaded then: the old handler resumed in the restored machine. Depends on the moment.
- **Fix:** `glue_rb_exec_load` (`runner/glue.c`) drops the waiting handler first (`svc_abandon`). It is the path of Reset
  game, rewind and execution-image save states.
- **Checked (scratch builds, headless, a reset at a chosen frame, 420 frames after it):** Aero Blasters 3 of 22 resets
  crashed before, 0 of 22 after; Gunstar Heroes 3 of 14 ended early before, 0 of 14 after; Mazin Saga 0 of 14 both ways.
- **Result:** the owner played the rebuilt Aero Blasters: good. All 100 ports rebuilt on 28 Dec; see `LOCAL_CHANGES.md`.

### One 30-46 ms hitch at frame 6 of every start (28 Dec 2026): fixed

- **Cause:** a new swap chain stalls once at about its sixth present.
- **Fix:** `warm_up` in `runner/main.c`; the hitch log line is one write. See `LOCAL_CHANGES.md`.
- **Checked (Aero Blasters, windowed starts, one at a time):** 13 of 14 starts hitched before, 0 of 9 after.
- **Result:** as above. After the rebuild, 9 other ports started without it (one had a single 36 ms hitch at frame 106 once).

### Dune - The Battle for Arrakis (USA): missions started with an empty map and ended at once

- Fixed: the C library's modulo helper pushes a continuation and jumps to code the interpreter has to run; the
  continuation never ran, so remainders were wrong and the mission loaded empty. Also fixed: indexed jumps were nested
  native calls, so the briefing's loop grew the native stack and stopped the session recording. Confirmed by the user in
  the running game (2026-12-26). See the `LOCAL_CHANGES.md` entry "Fixed: Dune's missions started empty". Other ports
  pick both up when rebuilt.

### Ecco: The Tides of Time (USA): froze in the 3D ring stage; black screen after START

- Fixed, ring stage: a work-RAM H-int handler parks the program at a `BRA *` by changing its return address, and the next
  one puts it back; the runner did not follow that. Fixed, black screen: a return through `JMP (A0)`, as in Ecco the
  Dolphin below. Both confirmed by the user in the running game (2026-12-26). See the `LOCAL_CHANGES.md` entries "Fixed:
  Ecco: The Tides of Time froze in the ring stage" and "Fixed: Ecco the Dolphin's controls were erratic".
- Not an error as far as known: one row of the water surface shows at the picture split (row 89). The game asks for line
  `$59` and the VDP register changes after that line. Not compared with hardware.
- Not looked into: the interpreter-only (LLE) test build goes black after the second title of the attract loop, where the
  native port shows the prologue. No port is built that way.
- Test runs without a window still read a connected controller and take other paths. Set
  `SDL_GAMECONTROLLER_IGNORE_DEVICES_EXCEPT=0x0001/0x0001` and turn the SDL joystick drivers off for them.

### Ecco the Dolphin (USA, Europe, Korea): controls erratic

- Fixed: START in the attract demo calls the game's C `longjmp`, and native code returned to its caller instead of to the
  `setjmp`, so the demo's autopilot kept steering. Behind it, the divide helper's return through `JMP (A0)` was run as a
  tail call. Confirmed by the user in the running game (2026-12-26). See the `LOCAL_CHANGES.md` entry "Fixed: Ecco the
  Dolphin's controls were erratic". The fix needs the recompiler: other ports pick it up when rebuilt.

### Dynamite Headdy (USA, Europe): froze on the TREASURE logo

- Fixed: `m68k_interp_run_ram_handler` counted JSR against RTS to find a work-RAM routine's return; the cube's polygon
  filler returns through addresses pushed with PEA, so the run ended two calls deep. Only refined builds froze. Confirmed
  by the user in the running game (2026-12-26). See the `LOCAL_CHANGES.md` entry "Fixed: Dynamite Headdy froze on the
  TREASURE logo".
- Same pattern, not changed: `m68k_interp_run_handler` (interpreted interrupt handlers) still counts JSR/RTS and would
  miss its RTE after a PEA/RTS pair. No game is known to hit it.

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
