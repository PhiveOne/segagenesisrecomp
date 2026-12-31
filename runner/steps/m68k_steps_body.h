/* m68k_steps_body.h - what the generated m68k_steps_NN.c share. */
#pragma GCC optimize("O2")
#include "m68k_interp.h"
#include "m68k_decoder.h"
#include "m68k_steps.h"
#define M68K_STEP_FILE
#define M68K_EXEC static inline __attribute__((always_inline, unused))
#include "m68k_execute.inl"

#define STEP(OP, WORDS, MN, SIZE, SRC, DST, REG, IMM, TARGET, HAS, TO_EA, PREDEC, MEMSHIFT)                            \
M68kiStatus m68k_step_##OP(uint32_t pc)                                                                                \
{                                                                                                                      \
    const uint16_t w1 = (WORDS) > 1 ? m68k_code16(pc + 2u) : 0, w2 = (WORDS) > 2 ? m68k_code16(pc + 4u) : 0;           \
    const uint16_t w3 = (WORDS) > 3 ? m68k_code16(pc + 6u) : 0, w4 = (WORDS) > 4 ? m68k_code16(pc + 8u) : 0;           \
    const M68KInstr ins = {.addr = pc, .mnemonic = (M68KMnemonic)(MN), .size = (M68KSize)(SIZE),                       \
        .words = {0x##OP, w1, w2, w3, w4}, .word_count = (WORDS), .byte_length = 2u * (WORDS), .src_ea = (SRC),        \
        .dst_ea = (DST), .reg = (REG), .imm32 = (IMM), .target_addr = (TARGET), .has_target = (HAS),                   \
        .dst_is_ea = (TO_EA), .predec_mem_form = (PREDEC), .mem_shift = (MEMSHIFT)};                                   \
    uint32_t next;                                                                                                     \
    g_m68ki_illegal_ea = 0;                                                                                            \
    const M68kiStatus st = exec_##MN(&ins, &next);                                                                     \
    if (st != M68KI_OK) return st;                                                                                     \
    if (g_m68ki_illegal_ea) { g_m68ki_bad_pc = pc; g_m68ki_bad_op = 0x##OP; return M68KI_HALT_UNIMPL; }                \
    g_cpu.PC = next & 0xFFFFFFu;                                                                                       \
    const int cycles = interp_estimate_cycles(&ins);                                                                   \
    m68k_step_account(cycles < 0 ? 4u : (uint32_t)cycles);                                                             \
    return M68KI_OK;                                                                                                   \
}
