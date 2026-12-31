#include "z80_steps_body.h"
#define STEP(op) static void step_##op(z80 *z) { exec_opcode_ddfd(z, 0x##op, &z->ix); }
ALL(STEP)
Z80Step *const z80_steps_dd[256] = {ALL(ENTRY)};
