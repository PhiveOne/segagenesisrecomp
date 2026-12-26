#ifndef GENESIS_OVERLAY_DRAW_H
#define GENESIS_OVERLAY_DRAW_H

#include <stdint.h>

/* ARGB8888 software primitives shared by the Genesis save and rewind panels.
 * Ported from the SNES runner's overlay drawing helpers. The explicit stride
 * keeps the bitmap font independent of SDL and of any game viewport size. */
void gen_ovl_fill_rect(uint32_t *dst, int stride, int height,
                       int x, int y, int width, int rect_height, uint32_t color);
void gen_ovl_stroke_rect(uint32_t *dst, int stride, int height,
                         int x, int y, int width, int rect_height, uint32_t color);
void gen_ovl_draw_char(uint32_t *dst, int stride, int height,
                       int x, int y, char c, uint32_t color, int scale);
void gen_ovl_draw_text(uint32_t *dst, int stride, int height,
                       int x, int y, const char *text, uint32_t color, int scale);

/* Local change (2026-12-26, RUNNER_MENUS.md sections 1 and 10): the performance overlay's card and the toasts share one
 * size and shape. For an output `out_height` pixels tall: the scale (1 at 1080 lines, 0.5 to 3), the font's dot in whole
 * pixels (capitals are 7 dots) and the corners' radius; gen_ovl_card_back fills a picture with `color` inside those
 * corners and leaves it clear outside (written, not blended).
 * Toasts: the overlay's 5x7 font at that dot, the menu's navy and text white (ARGB), a message's size, the navy box at Display > Menu opacity (0..100), and
 * the toast itself, drawn 1:1. The caller supplies width*height pixels. */
float gen_ovl_card_scale(int out_height);
int gen_ovl_card_dot(int out_height);
float gen_ovl_card_radius(int out_height);
void gen_ovl_card_back(uint32_t *dst, int width, int height, float radius, uint32_t color);
#define GEN_OVL_TOAST_BACK 0xFF101A31u
#define GEN_OVL_TOAST_TEXT 0xFFF2F1EAu
int gen_ovl_toast_text_width(const char *s, int dot);
void gen_ovl_toast_text(uint32_t *dst, int width, int height, int x, int y, int dot, const char *s);
void gen_ovl_notice_size(const char *text, int out_height, int *width, int *height);
void gen_ovl_toast_back(uint32_t *dst, int width, int height, int out_height, int opacity);
void gen_ovl_draw_notice(uint32_t *dst, int width, int height,
                         const char *text, int out_height, int opacity);

#endif
