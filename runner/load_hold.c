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

void genesis_load_hold_size(int out_height, int *width, int *height)
{
    const int dot = gen_ovl_card_dot(out_height);
    *width = 130 * dot;
    *height = 22 * dot;
}

void genesis_load_hold_draw(const GenesisLoadHold *h, uint64_t now_ms,
                            uint32_t *pixels, int out_height, int opacity)
{
    const int dot = gen_ovl_card_dot(out_height);
    int w, height;
    genesis_load_hold_size(out_height, &w, &height);
    memset(pixels, 0, (size_t)w * height * sizeof *pixels);
    if (!genesis_load_hold_visible(h)) return;
    /* Local change: the family's hold bar (rh_ui_hold), a toast */
    gen_ovl_toast_back(pixels, w, height, out_height, opacity);
    char text[40];
    snprintf(text, sizeof text, "Hold to load slot %d", h->slot);
    gen_ovl_toast_text(pixels, w, height, (w - gen_ovl_toast_text_width(text, dot)) / 2, 4 * dot, dot, text);
    const int x = 8 * dot, bar = w - 2 * x;
    gen_ovl_fill_rect(pixels, w, height, x, 15 * dot, bar, 3 * dot, 0xFF2C303Au);   /* (the family's RH_UI_EMPTY) */
    int filled = s_duration_ms
        ? (int)((uint64_t)bar * genesis_load_hold_elapsed(h, now_ms) / s_duration_ms) : bar;
    if (filled > bar) filled = bar;
    gen_ovl_fill_rect(pixels, w, height, x, 15 * dot, filled, 3 * dot, 0xFFFFC83Cu);   /* (RH_UI_ACCENT) */
}
