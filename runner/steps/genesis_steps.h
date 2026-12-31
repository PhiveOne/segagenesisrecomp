/* genesis_steps.h - the compiled steps: one compiled function per 68000 opcode word and per Z80 opcode, each made from the
 * interpreter's own instruction code (m68k_execute.inl, external/superzazu/z80_execute.inl). They run whatever has no
 * recompiled function, so nothing is interpreted, wherever the code is and whether or not an analysis found it.
 * docs/STEPS.md. GENESIS_STEPS comes from cmake/GenesisSteps.cmake; without it the interpreters run, as before. */
#ifndef GENESIS_STEPS_H
#define GENESIS_STEPS_H
#if defined(GENESIS_STEPS) && GENESIS_STEPS && !defined(GENESIS_COSIM)   /* (the step library has no co-simulation ticks) */
#define GENESIS_STEPS_LINKED 1
#ifdef __cplusplus
extern "C"
#endif
/* 1, or 0 when the environment has GENESIS_STEPS=0: the interpreters run instead, to compare with. Results are the same. */
int genesis_steps_on(void);
#else
#define GENESIS_STEPS_LINKED 0
static inline int genesis_steps_on(void) { return 0; }
#endif
#endif
