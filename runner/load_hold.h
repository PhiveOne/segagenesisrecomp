#ifndef GENESIS_LOAD_HOLD_H
#define GENESIS_LOAD_HOLD_H

#include <stdint.h>

/* Host input policy: wall-clock time, independent of guest speed or refresh. */
enum { GENESIS_LOAD_HOLD_MS = 1500, GENESIS_LOAD_HOLD_PAD = 1,
       GENESIS_LOAD_HOLD_KEYBOARD = 2 };
/* Local change: the bar's size for an output `out_height` pixels tall (the family's rh_ui_hold_size), and the pixels its
 * largest size takes. */
enum { GENESIS_LOAD_HOLD_MAX_PX = 130 * 6 * 22 * 6 };
void genesis_load_hold_size(int out_height, int *width, int *height);
typedef struct GenesisLoadHold {
    uint64_t started_ms;
    int source, slot, fired;
} GenesisLoadHold;

/* Local change: how long a hold must last before the state loads, in ms
 * (settings.ini [controller.states] load_hold, seconds). Defaults to
 * GENESIS_LOAD_HOLD_MS; 0 loads on the first update of a hold. */
void genesis_load_hold_set_duration_ms(unsigned ms);
unsigned genesis_load_hold_duration_ms(void);

void genesis_load_hold_cancel(GenesisLoadHold *hold);
void genesis_load_hold_begin(GenesisLoadHold *hold, int source, int slot,
                             uint64_t now_ms);
/* Returns the requested slot exactly once, after a continuous allowed hold.
 * Cancellation consumes this press: a fresh begin is required to try again. */
int genesis_load_hold_update(GenesisLoadHold *hold, uint64_t now_ms,
                             int held, int allowed);
int genesis_load_hold_visible(const GenesisLoadHold *hold);
unsigned genesis_load_hold_elapsed(const GenesisLoadHold *hold, uint64_t now_ms);
/* ARGB8888 notice; caller supplies genesis_load_hold_size's pixels. Local change (2026-12-26, RUNNER_MENUS.md section 1):
 * a toast, "Hold to load slot N" in the performance overlay's font and size, on the menu's navy at
 * `opacity` (Display > Menu opacity) with rounded corners and the family's bar; drawn 1:1. */
void genesis_load_hold_draw(const GenesisLoadHold *hold, uint64_t now_ms,
                            uint32_t *pixels, int out_height, int opacity);
#endif
