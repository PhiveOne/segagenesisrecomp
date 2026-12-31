#include "z80_steps_body.h"
#define STEP(op) static void step_##op(z80 *z, uint16_t addr) { exec_opcode_dcb(z, 0x##op, addr); }
ALL(STEP)
Z80StepAt *const z80_steps_dcb[256] = {ALL(ENTRY)};
