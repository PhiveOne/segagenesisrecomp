#include "z80_steps_body.h"
#define STEP(op) static void step_##op(z80 *z) { exec_opcode(z, 0x##op); }
ALL(STEP)
Z80Step *const z80_steps_main[256] = {ALL(ENTRY)};
