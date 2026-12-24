#include "load_hold.h"
#include "overlay_draw.h"
#include <stdio.h>
#include <string.h>

static unsigned s_duration_ms = GENESIS_LOAD_HOLD_MS;   /* Local change */
void genesis_load_hold_set_duration_ms(unsigned ms) { s_duration_ms = ms; }
unsigned genesis_load_hold_duration_ms(void) { return s_duration_ms; }

void genesis_load_hold_cancel(GenesisLoadHold *h)
{
    memset(h, 0, sizeof *h);
}

void genesis_load_hold_begin(GenesisLoadHold *h, int source, int slot,
                             uint64_t now_ms)
{
    if (h->source || (source != GENESIS_LOAD_HOLD_PAD &&
                      source != GENESIS_LOAD_HOLD_KEYBOARD) || slot < 1 || slot > 9)
        return;
    h->started_ms = now_ms;
    h->source = source;
    h->slot = slot;
    h->fired = 0;
}

unsigned genesis_load_hold_elapsed(const GenesisLoadHold *h, uint64_t now_ms)
{
    if (!h->source || now_ms < h->started_ms) return 0;
    uint64_t elapsed = now_ms - h->started_ms;
    return elapsed < s_duration_ms ? (unsigned)elapsed : s_duration_ms;
}

int genesis_load_hold_update(GenesisLoadHold *h, uint64_t now_ms,
                             int held, int allowed)
{
    if (!h->source) return 0;
    if (!held || !allowed || now_ms < h->started_ms) {
        genesis_load_hold_cancel(h);
        return 0;
    }
    if (!h->fired && genesis_load_hold_elapsed(h, now_ms) == s_duration_ms) {
        h->fired = 1;
        return h->slot;
    }
    return 0;
}

int genesis_load_hold_visible(const GenesisLoadHold *h)
{
    return h->source && !h->fired;
}

void genesis_load_hold_draw(const GenesisLoadHold *h, uint64_t now_ms,
                            uint32_t *pixels, int opacity)
{
    const int w = GENESIS_LOAD_HOLD_WIDTH, height = GENESIS_LOAD_HOLD_HEIGHT, dot = 2;
    memset(pixels, 0, w * height * sizeof *pixels);
    if (!genesis_load_hold_visible(h)) return;
    /* Local change (2026-12-24): the family's hold bar (rh_ui_hold): a toast's navy at the menu opacity, no border */
    gen_ovl_toast_back(pixels, w, height, opacity);
    char text[40];
    snprintf(text, sizeof text, "HOLD TO LOAD SLOT %d", h->slot);
    gen_ovl_draw_text(pixels, w, height, (w - ((int)strlen(text) * 8 * dot - dot)) / 2, 8, text,
                      GEN_OVL_TOAST_TEXT, dot);
    gen_ovl_fill_rect(pixels, w, height, 12, 30, w - 24, 6, 0xFF2C303Au);   /* (the family's RH_UI_EMPTY) */
    int filled = s_duration_ms
        ? (int)((w - 24) * genesis_load_hold_elapsed(h, now_ms) / s_duration_ms) : w - 24;
    if (filled > w - 24) filled = w - 24;
    gen_ovl_fill_rect(pixels, w, height, 12, 30, filled, 6, 0xFFFFC83Cu);   /* (RH_UI_ACCENT) */
}
