#include "z80_steps_body.h"
#define STEP(op) static void step_##op(z80 *z) { exec_opcode_ddfd(z, 0x##op, &z->iy); }
ALL(STEP)
Z80Step *const z80_steps_fd[256] = {ALL(ENTRY)};
