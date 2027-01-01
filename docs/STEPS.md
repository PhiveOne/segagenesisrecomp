# Compiled steps: no interpreted code (local change)

What has no recompiled function used to run in the interpreters: all of the Z80, 68000 code in RAM, code discovery
missed, and the main program after a return into the middle of a function. It now runs in **steps**: one compiled C
function per 68000 opcode word (53,116) and per Z80 opcode (256 each for the plain opcodes and the CB, ED, DD, FD and
DD CB / FD CB prefixes). A step reads its operands from memory when it runs, so it does not matter where the code is or whether
anything found it before. Recompiled functions are used first, as before; they are faster.

- **One copy of the behaviour.** `runner/m68k_execute.inl` and `runner/external/superzazu/z80_execute.inl` say what an
  instruction does and costs. The interpreters include them, and so do the steps, with the opcode as a constant. Fix an
  instruction there and both have it.
- **Timing, bus accesses and results are the interpreter's own.** `GENESIS_STEPS=0` in the environment runs the
  interpreters instead, to compare: pictures, sound and RAM must be identical.
- **One library for all games**: `runner/steps`, built by `cmake/GenesisSteps.cmake` in `.local/steps/<compiler>`, about
  a minute the first time. Every port links it, and grows by about 20 MB. Building a port or `UPDATE_RUNNERS.bat` keeps
  the library up to date; ports built at the same time wait for one another there.
- **Not in** `qa-stop` builds (they stop where there is no recompiled code), cross builds (Android) and compilers other
  than GCC and Clang. `-DGENESIS_STEPS=OFF` leaves them out as well. The interpreters then run as before.
- **Still interpreted:** the few 68000 words the interpreter does not implement and stops at (CHK, MOVEC, RESET, ILLEGAL
  and invalid words), and an instruction supplied by an interrupting device in Z80 interrupt mode 0, which the
  Genesis does not use.
- **Reports:** the Native row and `[NATIVE-SHARE]` count steps as native and now include the Z80. `[STEPS]` says how many
  68000 instructions were steps. The `floor_coverage.toml` lists are written as before, so refine still finds code to recompile. Since 2027-01-01 they also hold the code of a run that had not returned when the program ended.
- `M68kStepRecomp` (M68K_STEP_MODULES.md) is something else: it compiles one given program image, with its own timing.
