/*
 * m68k_interp.c — Tier-3 clean-room 68000 interpreter (the floor).
 *
 * See m68k_interp.h for the design. In one line: it REUSES the recompiler's
 * decoder (m68k_decoder.c) and MIRRORS code_generator.c's per-mnemonic
 * semantics exactly, executing on the g_cpu / m68k_read*-write* runtime ABI.
 * Every EA-resolution and flag formula here is a direct "emit C" -> "execute"
 * port of the corresponding code_generator.c helper. The supported production
 * parity check is recomp-vs-interpreter co-simulation; see COSIM.md.
 *
 * Precision over recall: anything not implemented HALTS LOUDLY (returns
 * M68KI_HALT_UNIMPL with g_m68ki_bad_pc/op set) — it never silently
 * mis-executes. Widening coverage is purely additive and always safe.
 */
#include "m68k_interp.h"
#include "m68k_decoder.h"   /* recompiler/src — added to the runner include path */
#include "rom_parser.h"     /* GenesisRom, rom_read* (decoder's fetch source)    */
#ifdef GENESIS_COSIM
#include "game_cycles.h"    /* game_insn_cost — clown-measured baked costs        */
#endif

#include "steps/genesis_steps.h"
#if GENESIS_STEPS_LINKED
#include "steps/m68k_steps.h"
#endif
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

/* ---- per-run diagnostics ---- */
uint32_t g_m68ki_bad_pc = 0;
uint16_t g_m68ki_bad_op = 0;
uint64_t g_m68ki_insn_count = 0;

/* Lifetime host telemetry, independent of capsule diagnostics and snapshots. */
uint64_t g_m68ki_retired_accounted_insns = 0;
uint64_t g_m68ki_retired_capsule_returns = 0;
int g_m68ki_rte_exit = 0;   /* Local change: see m68k_interp.h */
int g_m68ki_exit_rte = 0;

/* Local change: the anti-runaway guard counts instructions since the last
 * presented frame, not since the start of the run. A floor run reaches
 * glue_check_vblank like generated code, so a routine that waits across frames
 * (Panorama Cotton's pause loop at $000918 runs inside the floor-run state
 * routine $004F5E) keeps the frames advancing and is not a runaway. Counting
 * the whole run tripped the guard after about a minute of pause; the routine
 * was then declined and blacklisted, and the game stayed frozen after
 * unpausing. A loop that stops the frames still trips after
 * M68KI_INSN_GUARD instructions. */
extern uint64_t g_frame_count;
static uint64_t s_guard_frame, s_guard_insns;
static void insn_guard_reset(void) { s_guard_frame = g_frame_count; s_guard_insns = 0; }
static int insn_guard_tripped(void)
{
    if (g_frame_count != s_guard_frame) insn_guard_reset();
    return ++s_guard_insns > M68KI_INSN_GUARD;
}

/* Coverage discovery (see header): distinct call/jump targets this run. */
uint32_t g_m68ki_discover[M68KI_MAX_DISCOVER];
int      g_m68ki_discover_count = 0;
/* Local change: the same targets, kept until the end of the program. The list
 * above reaches floor_coverage.toml when its run returns, and a main program
 * that went into code without a function may never return. */
static uint8_t s_leads[(0x400000u >> 1) / 8u];
void m68ki_lead(uint32_t t) {
    if (t < 0x400000u && !(t & 1u)) s_leads[t >> 4] |= (uint8_t)(1u << (t >> 1 & 7u));
}
void m68ki_leads_drop(uint32_t entry) {
    for (int i = -1; i < g_m68ki_discover_count; i++) {
        const uint32_t t = i < 0 ? entry & 0xFFFFFFu : g_m68ki_discover[i];
        if (t < 0x400000u) s_leads[t >> 4] &= (uint8_t)~(1u << (t >> 1 & 7u));
    }
}
void m68ki_leads_each(void (*each)(uint32_t addr)) {
    for (uint32_t i = 0; i < sizeof s_leads; i++)
        for (uint32_t b = 0; s_leads[i] >> b; b++)
            if (s_leads[i] >> b & 1u) each((i * 8u + b) * 2u);
}
/* A run this long began at a place worth a function of its own, also when it is
 * in the middle of one: Sparkster's TRAP #0 returns into its start routine, and
 * all of the game then ran in that one continuation, calls and all. */
#define M68KI_LONG_RUN 2000u
void m68ki_discover(uint32_t t) {
    t &= 0xFFFFFFu;
    m68ki_lead(t);
    for (int i = 0; i < g_m68ki_discover_count; i++)
        if (g_m68ki_discover[i] == t) return;
    if (g_m68ki_discover_count < M68KI_MAX_DISCOVER)
        g_m68ki_discover[g_m68ki_discover_count++] = t;
}

/* Set when an instruction tries to write An through the general EA path. No
 * legal instruction does this (MOVEA/ADDA/LEA/ADDQ write An directly), so it
 * means an illegal encoding — only reachable when a fuzzed/garbage computed
 * jump lands on non-code bytes. The step wrapper turns it into a loud halt. */
int g_m68ki_illegal_ea = 0;

/* =========================================================================
 * Instruction fetch — ALL interpreter entry points decode through the live
 * bus view below (ROM + work RAM). A ROM-only view is NOT sufficient even
 * for the ROM-miss capsule: a missed ROM function's call tree can reach a
 * RAM-resident helper mid-body (RKA's end-of-stage sequencer at $023430
 * calls the $FFB1F2 shift stub), and a ROM-only fetch had to decline the
 * whole miss there — silent no-op, stage-end softlock. A PC outside ROM/RAM
 * halts loudly rather than decoding garbage.
 * ========================================================================= */
/* Bus-backed fetch view: decodes ROM from g_rom and RAM-RESIDENT code from
 * LIVE work RAM (own backend: g_ram is the authoritative WRAM). This is what
 * makes self-modifying copied handlers correct — RKA's H-int raster handler
 * patches its own source operand each HBlank, so its instruction bytes MUST
 * be fetched from RAM at execution time, never from a static ROM master. */
static uint8_t busview_fetch8(uint32_t addr, void *user) {
    (void)user;
    addr &= 0xFFFFFFu;
    if (addr >= 0xFF0000u) return g_ram[addr & 0xFFFFu];
    if (addr < ROM_SIZE)   return g_rom[addr];
    return 0xFFu;
}
static GenesisRom s_busview;
static int        s_busview_init = 0;
static const GenesisRom *busview(void) {
    if (!s_busview_init) {
        s_busview.rom_data       = g_rom;
        s_busview.rom_size       = 0x1000000u;   /* full 24-bit space */
        s_busview.read8_override = busview_fetch8;
        s_busview_init = 1;
    }
    return &s_busview;
}

/* A PC is fetchable when it points at ROM or work RAM. */
static int pc_fetchable(uint32_t pc) {
    pc &= 0xFFFFFFu;
    return pc < ROM_SIZE || pc >= 0xFF0000u;
}

/* ---- Executed-PC coverage (always-on ring; queried, never armed) ---------
 * Replaces the coverage the deleted clown68000 oracle used to provide. Every
 * instruction the interpreter retires marks a bit here, so the record is
 * complete from process start rather than from the moment a probe attached —
 * whether the interpreter is driving the whole program (the named LLE build)
 * or only running Tier-3 floor capsules.
 *
 * One bit per word-aligned address over the 4 MB cart space = 256 KB, lazily
 * allocated on first mark so a build that never interprets pays nothing. The
 * hot path is a shift and an OR, not a printf. */
#define M68KI_COV_WORDS  (0x400000u >> 1)          /* word-aligned PCs */
#define M68KI_COV_BYTES  ((M68KI_COV_WORDS + 7u) >> 3)
static uint8_t *s_exec_cov = NULL;

static void cov_mark(uint32_t pc) {
    if (pc >= 0x400000u) return;                   /* RAM-resident code: not cart */
    if (!s_exec_cov) {
        s_exec_cov = (uint8_t *)calloc(M68KI_COV_BYTES, 1);
        if (!s_exec_cov) return;
    }
    uint32_t i = pc >> 1;
    s_exec_cov[i >> 3] |= (uint8_t)(1u << (i & 7u));
}

int m68k_interp_cov_active(void) { return s_exec_cov != NULL; }

/* Append the executed set, one hex address per line, ascending. Returns the
 * count written, or -1 if nothing was ever interpreted. */
long m68k_interp_cov_dump(FILE *f) {
    if (!s_exec_cov) return -1;
    long n = 0;
    for (uint32_t i = 0; i < M68KI_COV_WORDS; i++) {
        if (s_exec_cov[i >> 3] & (1u << (i & 7u))) {
            fprintf(f, "%06X\n", i << 1);
            n++;
        }
    }
    return n;
}

#include "m68k_execute.inl"

/* The emit_cycle_accounting() tail, executed after one interpreted instruction. */
static void interp_account_cycles(const M68KInstr *ins) {
    int cyc = -1;
#ifdef GENESIS_COSIM
    /* Charge the SAME clown-measured cost the recompiled code was stamped with,
     * so g_audio_cycle_counter converges with the recomp instead of drifting on
     * a PRM estimate. Falls back to the estimate for addresses not in the table
     * (RAM-resident code). Gated to the cosim build for now — enabling it in the
     * shipping floor is a validated pacing change (see game_cycles.h). */
    cyc = game_insn_cost(ins->addr);
#endif
    if (cyc < 0) cyc = interp_estimate_cycles(ins);
    if (cyc < 0) cyc = 4;                          /* never stall the clock */
    g_native_insn_count++;
    ++g_m68ki_retired_accounted_insns;
    g_cycle_accumulator   += (uint32_t)cyc;
    g_audio_cycle_counter += (uint32_t)cyc;
    if (g_cycle_accumulator >= g_vblank_threshold)
        glue_check_vblank();
    /* Differential co-sim: advance the same monotonic checkpoint axis the
     * recompiled backend advances via emit_cycle_accounting's GEN_COSIM_TICK,
     * with the identical per-instruction cost — so both backends park at the
     * same axis value. No-op unless GENESIS_COSIM. */
    GEN_COSIM_TICK(cyc);
}

/* =========================================================================
 * Compiled steps: one compiled function per opcode word (m68k_steps.h). The extension words are read from memory when
 * the step runs, so code in RAM and code no analysis found run natively too.
 * ========================================================================= */
uint64_t g_m68k_step_insns = 0, g_m68k_step_returns = 0;
#if !GENESIS_STEPS_LINKED
typedef struct { M68kiStatus (*run)(uint32_t pc); int mnemonic; } M68kStep;
static void m68k_step_account(uint32_t cycles) { (void)cycles; }
#endif
/* Local change: a word of the $A000 or $F000 group is an exception through
 * vector 10 or 11, with the word's own address on the stack. Heavy Nova calls
 * its system that way ($FFxx, handler $013194). Only in the interpreter-only
 * build: in a fallback run such a word says that the target is not code. */
int genesis_force_interp(void);   /* runner/glue.c */
static int line_exception(uint32_t pc)
{
    const uint16_t w = m68k_code16(pc);
    if (!genesis_force_interp() || ((w & 0xF000u) != 0xA000u && (w & 0xF000u) != 0xF000u)) return 0;
    const uint32_t handler = m68k_read32((w & 0x4000u) ? 11u * 4u : 10u * 4u) & 0xFFFFFFu;
    if (handler < 0x200u || (handler & 1u) || !pc_fetchable(handler)) return 0;
    const uint16_t sr = g_cpu.SR;
    interp_set_sr((uint16_t)(sr | 0x2000u));
    push32(pc);
    push16(sr);
    g_cpu.SR = (uint16_t)((sr | 0x2000u) & 0x7FFFu);
    g_cpu.PC = handler;
    g_cycle_accumulator += 34u; g_audio_cycle_counter += 34u;
    return 1;
}

static int fetch_decoded(uint32_t pc, M68KInstr *ins, const M68kStep **step)
{
#if GENESIS_STEPS_LINKED
    if (genesis_steps_on()) {
        const uint16_t w = m68k_code16(pc);
        if (g_m68k_steps[w].run) {
            *step = &g_m68k_steps[w];
            ins->mnemonic = (M68KMnemonic)g_m68k_steps[w].mnemonic;
            return 1;
        }
    }
#else
    (void)step;
#endif
    return m68k_decode(busview(), pc, ins);
}
static int fetch_instruction(uint32_t pc, M68KInstr *ins, const M68kStep **step)
{
    const int known = fetch_decoded(pc, ins, step);
    if (!*step && line_exception(pc))
        return fetch_decoded(g_cpu.PC, ins, step);   /* the handler's first instruction */
    return known;
}
static M68kiStatus run_instruction(const M68KInstr *ins, const M68kStep *step)
{
    if (step) return step->run(g_cpu.PC & 0xFFFFFFu);
    uint32_t next;
    g_m68ki_illegal_ea = 0;
    cov_mark(ins->addr);
    M68kiStatus st = exec_one(ins, &next);
    if (st != M68KI_OK) return st;
    if (g_m68ki_illegal_ea) {                 /* illegal An-destination encoding */
        g_m68ki_bad_pc = ins->addr; g_m68ki_bad_op = ins->words[0];
        return M68KI_HALT_UNIMPL;
    }
    g_cpu.PC = next & 0xFFFFFFu;
    interp_account_cycles(ins);
    return M68KI_OK;
}
/* A handler's own RTE, which ends its run without being executed. */
static void account_peeked(const M68KInstr *ins, const M68kStep *step)
{
    if (step) m68k_step_account(20); else interp_account_cycles(ins);
}

/* =========================================================================
 * Public entries.
 * ========================================================================= */

/* Execute one instruction at g_cpu.PC; advance g_cpu.PC. */
M68kiStatus m68k_interp_step(void) {
    uint32_t pc = g_cpu.PC & 0xFFFFFFu;
    if (!pc_fetchable(pc)) { g_m68ki_bad_pc = pc; return M68KI_HALT_BADADDR; }
    if (interp_game_hook(pc)) { g_cpu.PC = pop32_rts() & 0xFFFFFFu; return M68KI_OK; }

    M68KInstr ins;
    const M68kStep *step = 0;
        if (!fetch_instruction(pc, &ins, &step)) {
        g_m68ki_bad_pc = pc; g_m68ki_bad_op = m68k_read16(pc);
        return M68KI_HALT_UNIMPL;
    }
    M68kiStatus st = run_instruction(&ins, step);
    if (st != M68KI_OK) return st;
    return M68KI_OK;
}

/* Run until PC == stop_pc (or halt). */
M68kiStatus m68k_interp_run(uint32_t entry_pc, uint32_t stop_pc) {
    g_cpu.PC = entry_pc & 0xFFFFFFu;
    g_m68ki_insn_count = 0;
    insn_guard_reset();
    g_m68ki_discover_count = 0;

    while (g_cpu.PC != (stop_pc & 0xFFFFFFu)) {
        M68kiStatus st = m68k_interp_step();
        if (st != M68KI_OK) return st;
        ++g_m68ki_insn_count;
        if (insn_guard_tripped()) {
            g_m68ki_bad_pc = g_cpu.PC; return M68KI_HALT_GUARD;
        }
    }
    return M68KI_OK;
}

/* ---------------------------------------------------------------------------
 * Framed capsule run — the edge-aware tier-3 fallback primitive.
 *
 * Runs from entry_pc tracking NET CALL DEPTH (JSR/BSR = +1, the matching
 * RTS/RTR = -1).  The run stops at the *depth-0* return — the point where the
 * capsule's own frame returns to whoever invoked the missed computed transfer.
 * Crucially, that final return is PEEKED, NOT POPPED: we read the return target
 * off A7 and exit with A7 UNCHANGED.  This makes the capsule A7-NEUTRAL, which
 * is what the native loose-A7 model requires — the caller (the generated JSR
 * site's `A7 += 4`, or the enclosing JSR for a JMP-tail/interior miss) performs
 * the single pop, exactly as if the missed code had been a native function
 * whose RTS compiles to `return;`.  Letting the interpreter pop here is the old
 * desync bug the charter guard worked around (double pop: capsule + native).
 *
 * Because the stop condition is "the frame returns" rather than "PC == a
 * specific address", this single capsule is correct for all three miss shapes:
 *   - computed JSR  (target is a fresh function entry; its top-level RTS),
 *   - computed JMP-tail (target shares the caller's frame; the shared RTS),
 *   - interior-label (a JMP landing inside a known function; that function's
 *     RTS) — the case the charter guard had to SKIP under the old model.
 *
 * On success: returns M68KI_OK and writes *out_exit_pc = the (peeked) return
 * target.  The caller validates that target is a plausible return; an
 * implausible one is an UNSAFE_EXIT (signal, never silent corruption).
 * On failure: HALT_* (target wasn't runnable code / runaway / bad fetch).
 *
 * RTE is deliberately NOT treated as a frame return: it unwinds an exception
 * frame, not a subroutine call, and must not appear at the top of a computed
 * dispatch frame — if one shows up the loop will run past it and surface as a
 * halt/guard rather than a silent mis-return.
 * ------------------------------------------------------------------------- */
/* Local change: a stack address for ordering, 24-bit with an empty stack at
 * the top of memory counted as $1000000 rather than 0. Devil Crash MD's SSP
 * is 0: with A7 = 0 at a run's entry every RTS compared at or above it and
 * ended the run at the first nested return. */
static uint32_t sp_order(uint32_t a) { return ((a - 1u) & 0xFFFFFFu) + 1u; }
/* Local change: a routine may push SR first and return with RTE, which then
 * takes the return address of the JSR that called it (Gynoug's handlers at
 * $03DFC2, called from its main loop at $008218). That is the run's own return,
 * like RTR's: SR is popped here, the slot stays for the caller. Going on
 * instead ran the caller's main loop inside the run until its limit. A run
 * entered by a jump after SR was pushed (Gynoug's $01A8D8) ends the same way a
 * little above its entry, when the PC taken follows a JSR or BSR. */
static int rte_returns_to_caller(uint32_t entry_sp) {
    if (!(g_cpu.SR & 0x2000u) || !(m68k_read16(g_cpu.A[7]) & 0x2000u)) return 0;
    const uint32_t at = sp_order(g_cpu.A[7] + 2u), entry = sp_order(entry_sp);
    if (at == entry) return 1;
    return !g_m68ki_rte_exit && at > entry && at - entry <= 0x100u &&
           glue_return_follows_jsr(m68k_read32(g_cpu.A[7] + 2u));
}


M68kiStatus m68k_interp_run_framed(uint32_t entry_pc, uint32_t *out_exit_pc) {
    g_cpu.PC = entry_pc & 0xFFFFFFu;
    g_m68ki_insn_count = 0;
    insn_guard_reset();
    g_m68ki_discover_count = 0;
    if (out_exit_pc) *out_exit_pc = 0;

    /* The capsule's own return is the one that would pop the caller's return
     * address, which sits at A7 on entry. Detect it by the stack position,
     * not by counting JSR/RTS: guest routines that drop their caller's frame
     * (`addq.l #4,sp` then RTS, e.g. Sonic 1's Sonic_Jump) unwind two levels
     * with one RTS, and a counter then runs on into the caller's code. */
    /* Local change: the entry frame is on the supervisor stack, also for a
     * run entered in user mode (see interp_set_sr); the run's own return is
     * only checked in supervisor mode. */
    const uint32_t entry_sp = interp_ssp();
    g_m68ki_exit_rte = 0;
    uint32_t ran = 0;   /* (the shared count starts again with each run nested in this one) */
    for (;;) {
        uint32_t pc = g_cpu.PC & 0xFFFFFFu;
        if (!pc_fetchable(pc)) { g_m68ki_bad_pc = pc; return M68KI_HALT_BADADDR; }
        if (interp_game_hook(pc)) {
            /* Implicit RTS: at the entry frame it is the capsule's own return (peeked). */
            if ((g_cpu.SR & 0x2000u) && sp_order(g_cpu.A[7]) >= sp_order(entry_sp)) {
                if (out_exit_pc) *out_exit_pc = m68k_read32(g_cpu.A[7]) & 0xFFFFFFu;
                return M68KI_OK;
            }
            g_cpu.PC = pop32_rts() & 0xFFFFFFu;
            continue;
        }

        M68KInstr ins;
        const M68kStep *step = 0;
        if (!fetch_instruction(pc, &ins, &step)) {
            g_m68ki_bad_pc = pc; g_m68ki_bad_op = m68k_read16(pc);
            return M68KI_HALT_UNIMPL;
        }

        /* The capsule's own return: peek, don't pop (A7-neutral). RTS pops PC;
         * RTR pops a CCR word first, so its PC is one word deeper. */
        if ((g_cpu.SR & 0x2000u) &&
            ((ins.mnemonic == MN_RTS && sp_order(g_cpu.A[7]) >= sp_order(entry_sp)) ||
             (ins.mnemonic == MN_RTR && sp_order(g_cpu.A[7] + 2u) >= sp_order(entry_sp)))) {
            uint32_t ret = (ins.mnemonic == MN_RTR)
                               ? m68k_read32(g_cpu.A[7] + 2u)
                               : m68k_read32(g_cpu.A[7]);
            if (ins.mnemonic == MN_RTR) {   /* Local change: restore CCR; only the slot stays */
                g_cpu.SR = (uint16_t)((g_cpu.SR & 0xFF00u) | (m68k_read16(g_cpu.A[7]) & 0x1Fu));
                g_cpu.A[7] += 2;
            }
            if (out_exit_pc) *out_exit_pc = ret & 0xFFFFFFu;
            if (step) ++g_m68k_step_returns; else ++g_m68ki_retired_capsule_returns;
            return M68KI_OK;
        }
        if (ins.mnemonic == MN_RTE && rte_returns_to_caller(entry_sp)) {
            interp_set_sr(m68k_read16(g_cpu.A[7]));
            g_cpu.A[7] += 2;
            if (out_exit_pc) *out_exit_pc = m68k_read32(g_cpu.A[7]) & 0xFFFFFFu;
            if (step) ++g_m68k_step_returns; else ++g_m68ki_retired_capsule_returns;
            return M68KI_OK;
        }
        /* Local change: the exception handler's own RTE (see m68k_interp.h). */
        if (g_m68ki_rte_exit && ins.mnemonic == MN_RTE && (g_cpu.SR & 0x2000u) &&
            sp_order(g_cpu.A[7]) >= sp_order(entry_sp)) {
            M68kiStatus rst = run_instruction(&ins, step);
            if (rst != M68KI_OK) return rst;
            g_m68ki_exit_rte = 1;
            if (out_exit_pc) *out_exit_pc = g_cpu.PC;
            return M68KI_OK;
        }

        M68kiStatus st = run_instruction(&ins, step);
        if (st != M68KI_OK) return st;

        ++g_m68ki_insn_count;
        if (++ran == M68KI_LONG_RUN) m68ki_lead(entry_pc & 0xFFFFFFu);   /* Local change */
        if (insn_guard_tripped()) {
            g_m68ki_bad_pc = g_cpu.PC; return M68KI_HALT_GUARD;
        }
    }
}

/* Local change: a resumed run ended at a return. When it had dropped return
 * addresses above its own entry level, the native callers they belong to are
 * skipped, as by a generated RTS. */
static void resume_returned(uint32_t entry_sp)
{
    const uint32_t above = (uint32_t)(sp_order(g_cpu.A[7]) - sp_order(entry_sp));
    if (sp_order(g_cpu.A[7]) > sp_order(entry_sp) && above >= 4u && above <= 0x100u)
        g_rte_pending = glue_return_slots(g_cpu.A[7] - above, g_cpu.A[7]);   /* A7 holds 32 bits, entry_sp 24 */
}

/* Local change: see m68k_interp.h. */
M68kiStatus m68k_interp_run_resume(uint32_t entry_pc, int (*native)(uint32_t addr)) {
    g_cpu.PC = entry_pc & 0xFFFFFFu;
    g_m68ki_insn_count = 0;
    insn_guard_reset();
    g_m68ki_discover_count = 0;
    const uint32_t entry_sp = g_cpu.A[7] & 0xFFFFFFu;
    uint32_t ran = 0;   /* (the shared count starts again with each run nested in this one) */
    for (;;) {
        uint32_t pc = g_cpu.PC & 0xFFFFFFu;
        if (!pc_fetchable(pc)) { g_m68ki_bad_pc = pc; return M68KI_HALT_BADADDR; }
        if (interp_game_hook(pc)) {
            if (sp_order(g_cpu.A[7]) >= sp_order(entry_sp)) return M68KI_OK;
            g_cpu.PC = pop32_rts() & 0xFFFFFFu;
            continue;
        }
        M68KInstr ins;
        const M68kStep *step = 0;
        if (!fetch_instruction(pc, &ins, &step)) {
            g_m68ki_bad_pc = pc; g_m68ki_bad_op = m68k_read16(pc);
            return M68KI_HALT_UNIMPL;
        }
        if ((ins.mnemonic == MN_RTS && sp_order(g_cpu.A[7]) >= sp_order(entry_sp)) ||
            (ins.mnemonic == MN_RTR && sp_order(g_cpu.A[7] + 2u) >= sp_order(entry_sp))) {
            if (ins.mnemonic == MN_RTR) {   /* restore CCR; the slot stays */
                g_cpu.SR = (uint16_t)((g_cpu.SR & 0xFF00u) | (m68k_read16(g_cpu.A[7]) & 0xFFu));
                g_cpu.A[7] += 2;
            }
            resume_returned(entry_sp);
            return M68KI_OK;
        }
        if (ins.mnemonic == MN_RTE && rte_returns_to_caller(entry_sp)) {
            interp_set_sr(m68k_read16(g_cpu.A[7]));
            g_cpu.A[7] += 2;
            return M68KI_OK;
        }
        M68kiStatus st = run_instruction(&ins, step);
        if (st != M68KI_OK) return st;
        ++g_m68ki_insn_count;
        if (++ran == M68KI_LONG_RUN) m68ki_lead(entry_pc & 0xFFFFFFu);
        if ((ins.mnemonic == MN_JSR || ins.mnemonic == MN_BSR) && native && native(g_cpu.PC)) {
            /* The return address is pushed; the recompiled callee leaves it
             * for its caller to pop, and may have rewritten it. */
            const uint32_t slot = g_cpu.A[7], ret = glue_peek32(slot);
            g_rte_pending = 0;
            recomp_call_addr(g_cpu.PC);
            const int skipped = g_rte_pending;
            g_rte_pending = 0;
            /* Local change: as a generated call site. The callee may have
             * popped the slot itself (Thunder Force IV's sound call $00C200;
             * popping once more ran the vector table as code), or have
             * returned past this run's own caller. */
            if (!skipped && ((g_cpu.A[7] - slot) & 0xFFFFFFu) == 4u) {
                g_cpu.PC = ret & 0xFFFFFFu;
                continue;
            }
            if (skipped && sp_order(g_cpu.A[7]) >= sp_order(entry_sp)) {
                resume_returned(entry_sp);
                return M68KI_OK;
            }
            g_cpu.PC = glue_peek32(g_cpu.A[7]) & 0xFFFFFFu;
            g_cpu.A[7] += 4;
        }
    }
}

/* ---------------------------------------------------------------------------
 * Interrupt-handler run (FORCE_INTERP; also used by co-sim pairing #1).
 *
 * Interprets an interrupt HANDLER BODY from its autovector entry, stopping at
 * the handler's own depth-0 RTE — the exact analog of what the recompiled
 * g_game_spec.call_vblank()/call_hblank() do inside glue's own_deliver_vint /
 * glue_own_interrupt: run the handler for its SIDE EFFECTS (RAM / chip / Z80
 * mailbox writes) with the caller's save/restore around it. The RTE is PEEKED,
 * not executed: glue set A7 = intr_stack with no real exception frame pushed
 * (matching the recomp model), and discards g_cpu afterward, so popping would
 * read garbage. Net call depth (JSR/BSR +1, RTS/RTR -1) keeps a nested
 * subroutine's RTE-free returns from ending the run early.
 * ------------------------------------------------------------------------- */
M68kiStatus m68k_interp_run_handler(uint32_t entry_pc) {
    g_cpu.PC = entry_pc & 0xFFFFFFu;
    g_m68ki_insn_count = 0;
    insn_guard_reset();
    g_m68ki_discover_count = 0;

    int depth = 0;
    int trap_depth = 0;   /* TRAPs taken inside the handler, not yet RTE'd */
    const uint32_t entry_sp = interp_ssp();   /* Local change */
    for (;;) {
        uint32_t pc = g_cpu.PC & 0xFFFFFFu;
        /* Local change: handlers may run code in work RAM (Thunder Force
         * II/III jump to a routine they copied to $FFxxxx), as the other
         * interpreter loops allow (pc_fetchable). */
        if (!pc_fetchable(pc)) { g_m68ki_bad_pc = pc; return M68KI_HALT_BADADDR; }
        if (interp_game_hook(pc)) {
            /* Implicit RTS; at depth 0 it ends the handler body like RTE. */
            if (depth == 0) return M68KI_OK;
            g_cpu.PC = pop32_rts() & 0xFFFFFFu;
            depth--;
            continue;
        }

        M68KInstr ins;
        /* ROM-only handler body (guarded by the ROM_SIZE check above); busview()
         * returns identical bytes for pc < ROM_SIZE. (romview() was removed when
         * the interpreter moved to a unified live bus view.) */
        const M68kStep *step = 0;
        if (!fetch_instruction(pc, &ins, &step)) {
            g_m68ki_bad_pc = pc; g_m68ki_bad_op = m68k_read16(pc);
            return M68KI_HALT_UNIMPL;
        }

        /* An RTE that closes a TRAP taken inside this handler is executed
         * normally (it pops the frame the TRAP pushed); only the handler's
         * own RTE ends the run. Local change: so is an RTE below the entry
         * stack level, through a frame the handler pushed to lower its mask
         * and go on (Mazin Saga; see rte_continues_handler in glue.c). */
        if (depth == 0 && trap_depth == 0 && ins.mnemonic == MN_RTE &&
            sp_order(interp_ssp()) >= sp_order(entry_sp)) {
            account_peeked(&ins, step);
            return M68KI_OK;                 /* handler's own return — stop, don't pop */
        }

        M68kiStatus st = run_instruction(&ins, step);
        if (st != M68KI_OK) return st;
        if (ins.mnemonic == MN_JSR || ins.mnemonic == MN_BSR)
            depth++;
        else if (ins.mnemonic == MN_RTS || ins.mnemonic == MN_RTR)
            depth--;
        else if (ins.mnemonic == MN_TRAP)
            trap_depth++;
        else if (ins.mnemonic == MN_RTE && trap_depth > 0)
            trap_depth--;

        ++g_m68ki_insn_count;
        if (insn_guard_tripped()) {
            g_m68ki_bad_pc = g_cpu.PC; return M68KI_HALT_GUARD;
        }
    }
}

/* ---------------------------------------------------------------------------
 * RAM-handler capsule — execute RAM-RESIDENT code from LIVE memory.
 *
 * Games install interrupt handlers and helper stubs by copying (and then
 * PATCHING) code in work RAM: RKA's H-int raster handler advances its own
 * MOVE source operand each HBlank, and its per-scene installer parameterizes
 * that operand at copy time. Statically redirecting such a body to its ROM
 * master executes FROZEN operands — the class of bug behind RKA's dead
 * per-line VSRAM raster. This capsule decodes every instruction from the
 * live bus view (busview: RAM + ROM), so self-modifications take effect on
 * the very next fetch, exactly like hardware.
 *
 * Exit contract (mirrors the generated code's ABI):
 *   - the capsule's own RTS/RTR (see ram_own_return): PEEK the return target
 *     without popping (A7-neutral);
 *     the generated caller performs the single pop — identical to the framed
 *     capsule and to recomp_dispatch_ram_stub's old hand-decoded RTS path.
 *   - RTE at any depth: the generated equivalent is `g_rte_pending = 1;
 *     return;` with each JSR level unwinding its own +4 — so set
 *     g_rte_pending, unwind the guest stack by 4*depth, and exit. This is
 *     how interrupt-handler bodies return to glue's delivery wrapper.
 * Cycle accounting runs per instruction (interp_account_cycles), the same
 * tail the generated code emits.
 * ------------------------------------------------------------------------- */
/* Local change: the JSR/BSR return addresses a RAM capsule has pushed and not
 * yet consumed, by the stack address of each. An RTS is the capsule's own only
 * at the entry stack level; counting JSR against RTS is not enough, because an
 * RTS can also take an address the code pushed with PEA. Dynamite Headdy's
 * polygon filler at $FF5344 pushes two that way and jumps into unrolled code
 * that ends in RTS: the count reached zero two calls deep, the run ended
 * there, and the native caller popped the leftover return addresses as its
 * saved registers. */
#define RAM_CALL_SLOTS 256
typedef struct RamCalls { int n; uint32_t slot[RAM_CALL_SLOTS]; } RamCalls;

static void ram_call_pushed(RamCalls *c)
{
    if (c->n < RAM_CALL_SLOTS) c->slot[c->n++] = sp_order(g_cpu.A[7]);
}
/* Forget the slots the stack pointer has moved past. */
static void ram_call_prune(RamCalls *c)
{
    while (c->n > 0 && c->slot[c->n - 1] < sp_order(g_cpu.A[7])) c->n--;
}
/* 1 when a return through the address at `slot` leaves the capsule. A return
 * through the newest call's own slot never does, whatever stack it is on. */
static int ram_own_return(const RamCalls *c, uint32_t slot, uint32_t entry_sp, uint16_t entry_sr)
{
    slot = sp_order(slot);
    if (c->n > 0 && c->slot[c->n - 1] == slot) return 0;
    return !((g_cpu.SR ^ entry_sr) & 0x2000u) && slot >= sp_order(entry_sp);
}

M68kiStatus m68k_interp_run_ram_handler(uint32_t entry_pc, uint32_t *out_exit_pc)
{
    g_cpu.PC = entry_pc & 0xFFFFFFu;
    g_m68ki_insn_count = 0;
    insn_guard_reset();
    g_m68ki_discover_count = 0;
    if (out_exit_pc) *out_exit_pc = 0;

    RamCalls calls; calls.n = 0;   /* Local change: was a JSR/RTS count */
    const uint32_t entry_sp = g_cpu.A[7];
    const uint16_t entry_sr = g_cpu.SR;
    int trap_depth = 0;   /* TRAPs taken inside the capsule, not yet RTE'd */
    for (;;) {
        uint32_t pc = g_cpu.PC & 0xFFFFFFu;
        if (!pc_fetchable(pc)) { g_m68ki_bad_pc = pc; return M68KI_HALT_BADADDR; }
        if (interp_game_hook(pc)) {
            /* Implicit RTS: at the entry level the capsule's own return (peeked). */
            if (ram_own_return(&calls, g_cpu.A[7], entry_sp, entry_sr)) {
                if (out_exit_pc) *out_exit_pc = m68k_read32(g_cpu.A[7]) & 0xFFFFFFu;
                return M68KI_OK;
            }
            g_cpu.PC = pop32_rts() & 0xFFFFFFu;
            ram_call_prune(&calls);
            continue;
        }

        M68KInstr ins;
        const M68kStep *step = 0;
        if (!fetch_instruction(pc, &ins, &step)) {
            g_m68ki_bad_pc = pc; g_m68ki_bad_op = m68k_read16(pc);
            return M68KI_HALT_UNIMPL;
        }

        /* The capsule's own return: peek, don't pop (A7-neutral). */
        if ((ins.mnemonic == MN_RTS || ins.mnemonic == MN_RTR) &&
            ram_own_return(&calls, g_cpu.A[7] + (ins.mnemonic == MN_RTR ? 2u : 0u), entry_sp, entry_sr)) {
            uint32_t ret = (ins.mnemonic == MN_RTR)
                               ? m68k_read32(g_cpu.A[7] + 2u)
                               : m68k_read32(g_cpu.A[7]);
            if (ins.mnemonic == MN_RTR) {   /* Local change: restore CCR; only the slot stays */
                g_cpu.SR = (uint16_t)((g_cpu.SR & 0xFF00u) | (m68k_read16(g_cpu.A[7]) & 0x1Fu));
                g_cpu.A[7] += 2;
            }
            if (out_exit_pc) *out_exit_pc = ret & 0xFFFFFFu;
            if (step) ++g_m68k_step_returns; else ++g_m68ki_retired_capsule_returns;
            return M68KI_OK;
        }

        /* RTE: generated-code semantics — no exception frame was pushed by
         * glue's delivery wrapper, so nothing is popped. Unwind any nested
         * JSR return addresses this capsule pushed, flag the skip-return,
         * and hand control back to the C caller. */
        /* An RTE closing a TRAP taken inside this capsule pops normally. */
        if (ins.mnemonic == MN_RTE && trap_depth == 0) {
            ram_call_prune(&calls);
            g_cpu.A[7] += 4u * (uint32_t)calls.n;
            g_rte_pending = 1;
            genesis_rte_raised();   /* Local change: a real RTE (runner/glue.c) */
            account_peeked(&ins, step);
            return M68KI_OK;
        }

        M68kiStatus st = run_instruction(&ins, step);
        if (st != M68KI_OK) return st;

        if (ins.mnemonic == MN_JSR || ins.mnemonic == MN_BSR)
            ram_call_pushed(&calls);
        else if (ins.mnemonic == MN_RTS || ins.mnemonic == MN_RTR)
            ram_call_prune(&calls);
        else if (ins.mnemonic == MN_TRAP)
            trap_depth++;
        else if (ins.mnemonic == MN_RTE && trap_depth > 0)
            trap_depth--;

        ++g_m68ki_insn_count;
        if (insn_guard_tripped()) {
            g_m68ki_bad_pc = g_cpu.PC; return M68KI_HALT_GUARD;
        }
    }
}
