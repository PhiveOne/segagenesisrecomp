/* z80_steps.h - compiled Z80 steps, by opcode; the prefixes lead to the other tables. */
#ifndef Z80_STEPS_H
#define Z80_STEPS_H
#include "../external/superzazu/z80.h"
typedef void Z80Step(z80 *z);
typedef void Z80StepAt(z80 *z, uint16_t addr);   /* DD CB d op, FD CB d op: the address is known */
extern Z80Step *const z80_steps_main[256], *const z80_steps_cb[256], *const z80_steps_ed[256], *const z80_steps_dd[256],
    *const z80_steps_fd[256];
extern Z80StepAt *const z80_steps_dcb[256];
#endif
