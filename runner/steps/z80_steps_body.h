/* z80_steps_body.h - what the z80_steps_*.c share. Each names one table and how its opcodes execute. */
#include "z80_steps.h"
#define Z80_EXEC static inline __attribute__((always_inline, unused))
/* The opcode byte is read once, then the step for it runs. */
#define EXEC_MAIN(z, op) z80_steps_main[op](z)
#define EXEC_CB(z, op) do { const uint8_t next_ = (op); z80_steps_cb[next_](z); } while (0)
#define EXEC_ED(z, op) do { const uint8_t next_ = (op); z80_steps_ed[next_](z); } while (0)
#define EXEC_DD(z, op) do { const uint8_t next_ = (op); z80_steps_dd[next_](z); } while (0)
#define EXEC_FD(z, op) do { const uint8_t next_ = (op); z80_steps_fd[next_](z); } while (0)
#define EXEC_DCB(z, op, addr) z80_steps_dcb[op](z, addr)
#pragma GCC diagnostic ignored "-Wunused-function"
#include "../external/superzazu/z80_execute.inl"
#define ROW(M, h) M(h##0) M(h##1) M(h##2) M(h##3) M(h##4) M(h##5) M(h##6) M(h##7) M(h##8) M(h##9) M(h##A) M(h##B) M(h##C) M(h##D) M(h##E) M(h##F)
#define ALL(M) ROW(M, 0) ROW(M, 1) ROW(M, 2) ROW(M, 3) ROW(M, 4) ROW(M, 5) ROW(M, 6) ROW(M, 7) ROW(M, 8) ROW(M, 9) ROW(M, A) ROW(M, B) ROW(M, C) ROW(M, D) ROW(M, E) ROW(M, F)
#define ENTRY(op) [0x##op] = step_##op,
