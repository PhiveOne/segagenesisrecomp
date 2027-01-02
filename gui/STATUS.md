# NativeMD: status

2027-01-01: working. 142 games were made with both searches, and every port gave the same picture, sound and memory as the interpreters in scripted play.

`NativeMD.exe` is built from `src/` and `assets/toolkit.zip`; the toolkit is built from the folder above by `tools/make_toolkit.py`.
See `README.md` for using and building it and `PLAN.md` for how it works and what was found.

## Not checked

- Sound by ear, a controller, and long play.
- A PC without developer tools.
- Cartridges with a save chip other than Sega's 24C01 (NBA Jam, Mega Man: The Wily Wars and others). See `IMPROVEMENTS.md` in the folder above.

## To go on

- After a change in the recompiler or runner: `build-release.bat toolkit`. With `CARGO_TARGET_DIR` set, the script would copy an old program; unset it.
- Quick tests: `cargo test --release`. With games: see the end of "Building it" in the README. Then
  `python tools/unseen.py 60 <ports> <ports>` plays two folders of ports on new input against the interpreters. Look at its last figures too: a game can
  equal the interpreters in every frame and still be stuck.
- `.build` is scratch. It can be deleted; `.build/sdl3` saves building SDL3 again.
