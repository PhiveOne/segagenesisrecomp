/* perf_overlay.c - Local change: the performance overlay (perf_overlay.h).
 *
 * Ported from capcomcps1recomp's runtime/host/perf_overlay.cpp, after
 * Super3D 0.7.0's metrics panel (runtime/src/overlay/overlay.cpp; MIT License,
 * Copyright (c) 2026 vfjoo888). The same readouts, colours and graph: names in
 * colour with values beside them (green at the target frame rate, amber a
 * little under, red well under), the last 300 frame times from 0 to 50 ms with
 * lines at 16.7 and 33.3 ms, and a histogram of the last minute, on a
 * translucent rounded card in Super3D's dark "Cobalt" colours. Drawn in
 * software, so it needs no ImGui. Local change (2026-12-24, owner: "Use the family's 5x7 font for the performance
 * overlay"): a 5x7 dot font (overlay_font5x7.h; Adafruit_GFX's since 2026-12-26), its mixed-case row names and its sizes
 * (C:\agent\RUNNER_MENUS.md section 10), in place of the runner's 8x8 capitals. */
#include "perf_overlay.h"

#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "overlay_font5x7.h"
#include "overlay_draw.h"   /* Local change: the size, corners and opacity shared with the toasts */

#define HISTORY 300
#define LONG_N  3600
#define BINS    1000            /* 0.1 ms each, 0-100 ms; the last takes everything slower */
#define BARS    50              /* histogram bars of 1 ms, 0-50 ms */

static double   s_intervals[HISTORY];   /* ms between frames */
static int      s_frames[HISTORY];      /* guest frames run for each */
static size_t   s_next, s_count;
static uint64_t s_previous_ns;
static double   s_target = 60000.0 / 1001.0;

static float    s_long[LONG_N];
static uint32_t s_bins[BINS];
static size_t   s_long_next, s_long_count, s_long_hitches;

static double   s_stages[PERF_STAGE_COUNT];
static double   s_audio_ms;
static unsigned s_dry, s_dry_seen;
static char     s_pacing[32];
static char     s_backend[32];   /* Local change (SDL3): the GPU row */
static uint64_t s_presents, s_hitches_total, s_log_window_ns, s_suppressed;
static int      s_logged_in_window;
static const char *const k_stage_names[PERF_STAGE_COUNT] =
    {"events", "emulate", "audio", "host", "wait", "present"};

static uint32_t *s_pixels;
static size_t    s_pixels_cap;

static int bin_of(double ms)
{
    int b = (int)(ms * 10.0);
    return b < 0 ? 0 : b >= BINS ? BINS - 1 : b;
}
static double hitch_ms(void) { return 1500.0 / s_target; }

static void long_add(double ms)
{
    if (s_long_count == LONG_N) {
        float old = s_long[s_long_next];
        s_bins[bin_of(old)]--;
        if (old > hitch_ms()) s_long_hitches--;
    } else {
        s_long_count++;
    }
    s_long[s_long_next] = (float)ms;
    s_bins[bin_of(ms)]++;
    if (ms > hitch_ms()) s_long_hitches++;
    s_long_next = (s_long_next + 1) % LONG_N;
}

/* The mean rate of the slowest `fraction` of the window's frames, in frames
 * per second (0 with no frames). */
static double low_fps(double fraction)
{
    if (!s_long_count) return 0;
    size_t want = (size_t)ceil((double)s_long_count * fraction);
    if (want < 1) want = 1;
    size_t taken = 0;
    double sum = 0;
    for (int b = BINS - 1; b >= 0 && taken < want; b--) {
        size_t n = s_bins[b] < want - taken ? s_bins[b] : want - taken;
        sum += (double)n * (b + 0.5) / 10.0;
        taken += n;
    }
    return sum > 0 ? (double)taken * 1000.0 / sum : 0;
}

static void log_hitch(uint64_t now_ns, double ms)
{
    if (now_ns - s_log_window_ns > 1000000000ull) {   /* at most 10 lines a second */
        if (s_suppressed)
            fprintf(stderr, "[perf] (%llu more hitches not shown)\n", (unsigned long long)s_suppressed);
        s_log_window_ns = now_ns;
        s_logged_in_window = 0;
        s_suppressed = 0;
    }
    if (++s_logged_in_window > 10) { s_suppressed++; return; }
    char line[256];
    int at = snprintf(line, sizeof line, "[perf] hitch: %.1f ms at frame %llu (", ms,
                      (unsigned long long)s_presents);
    for (int i = 0; i < PERF_STAGE_COUNT && at > 0 && at < (int)sizeof line; i++)
        at += snprintf(line + at, sizeof line - at, "%s%s %.1f", i ? ", " : "", k_stage_names[i], s_stages[i]);
    if (at > 0 && at < (int)sizeof line)
        snprintf(line + at, sizeof line - at, ") sound %.0f ms buffered%s", s_audio_ms,
                 s_dry != s_dry_seen ? ", ran dry" : "");
    /* In one write: stderr is unbuffered, and a write per character can hold
     * the next frame up. */
    size_t n = strlen(line);
    if (n > sizeof line - 2) n = sizeof line - 2;
    line[n] = '\n';
    fwrite(line, 1, n + 1, stderr);
}

void perf_overlay_stages(const double ms[PERF_STAGE_COUNT], double audio_ms, unsigned dry)
{
    memcpy(s_stages, ms, sizeof s_stages);
    s_audio_ms = audio_ms;
    s_dry = dry;
}

/* Local change: the Native row, the share of the last half second's instructions that ran as compiled code, %
 * (below 0: no row). Unsigned differences: a state loaded may set the counts back, which starts the measure again. */
#define EXECUTION_FRAMES 30
static double   s_native = -1;
static uint64_t s_native_from, s_interpreted_from;
static int      s_execution_frames;
void perf_overlay_execution(uint64_t native, uint64_t interpreted)
{
    const uint64_t n = native - s_native_from, i = interpreted - s_interpreted_from;
    const int back = (int)((n | i) >> 63);
    if (s_execution_frames && !back && ++s_execution_frames <= EXECUTION_FRAMES) return;
    if (s_execution_frames && !back && n + i) s_native = 100.0 * (double)n / ((double)n + (double)i);
    s_native_from = native;
    s_interpreted_from = interpreted;
    s_execution_frames = 1;
}

/* Local change (SDL3): the rendering backend actually in use, for the GPU row */
void perf_overlay_set_backend(const char *text)
{
    snprintf(s_backend, sizeof s_backend, "%s", text ? text : "");
}

void perf_overlay_set_pacing(const char *text)
{
    snprintf(s_pacing, sizeof s_pacing, "%s", text ? text : "");
}

void perf_overlay_presented(uint64_t now_ns, int guest_frames, double target_hz)
{
    if (target_hz > 0) s_target = target_hz;
    if (s_previous_ns && now_ns > s_previous_ns) {
        double ms = (double)(now_ns - s_previous_ns) / 1e6;
        if (ms > 0 && ms < 10000) {
            s_intervals[s_next] = ms;
            s_frames[s_next] = guest_frames;
            s_next = (s_next + 1) % HISTORY;
            if (s_count < HISTORY) s_count++;
            long_add(ms);
            s_presents++;
            if (ms > hitch_ms()) {
                s_hitches_total++;
                log_hitch(now_ns, ms);
            }
        }
    }
    s_dry_seen = s_dry;
    s_previous_ns = now_ns;
}

void perf_overlay_summary(void)
{
    if (!s_presents) return;
    fprintf(stderr, "[perf] %llu frames timed, %llu hitches (over %.1f ms); last minute: "
                    "1%% low %.1f FPS, 0.1%% low %.1f FPS, sound ran dry %u times\n",
            (unsigned long long)s_presents, (unsigned long long)s_hitches_total, hitch_ms(),
            low_fps(0.01), low_fps(0.001), s_dry);
}

void perf_overlay_reset(void) { s_previous_ns = 0; }

/* ---- drawing ------------------------------------------------------------- */

typedef struct { uint8_t r, g, b, a; } Rgba;
static const Rgba k_accent = {79, 158, 255, 255}, k_accent2 = {130, 217, 255, 255},
                  k_text = {244, 247, 252, 255}, k_dim = {172, 184, 204, 255},
                  k_good = {74, 222, 128, 255}, k_warn = {250, 204, 21, 255},
                  k_bad = {248, 113, 113, 255}, k_white = {255, 255, 255, 0};
#define CARD_BACK 0x000F141Du   /* its alpha is the menu's opacity (perf_overlay_set_opacity) */
static int s_opacity = 75;
void perf_overlay_set_opacity(int percent) { s_opacity = percent < 0 ? 0 : percent > 100 ? 100 : percent; }

static Rgba with_alpha(Rgba c, int a) { c.a = (uint8_t)(a < 0 ? 0 : a > 255 ? 255 : a); return c; }
static uint32_t argb(Rgba c) { return (uint32_t)c.a << 24 | (uint32_t)c.r << 16 | (uint32_t)c.g << 8 | c.b; }

/* A rectangle blended over the card, keeping the card's own alpha (where the
 * card is clear, so is this). */
static void blend(int width, int height, float x, float y, float w, float h, Rgba c)
{
    int x0 = (int)floorf(x), y0 = (int)floorf(y), x1 = (int)ceilf(x + w), y1 = (int)ceilf(y + h);
    if (x0 < 0) x0 = 0;
    if (y0 < 0) y0 = 0;
    if (x1 > width) x1 = width;
    if (y1 > height) y1 = height;
    for (int py = y0; py < y1; py++) {
        uint32_t *row = s_pixels + (size_t)py * (size_t)width;
        for (int px = x0; px < x1; px++) {
            uint32_t under = row[px], ua = under >> 24;
            if (!ua) continue;
            uint32_t r = (((under >> 16) & 0xFF) * (255u - c.a) + c.r * c.a) / 255u;
            uint32_t g = (((under >> 8) & 0xFF) * (255u - c.a) + c.g * c.a) / 255u;
            uint32_t b = ((under & 0xFF) * (255u - c.a) + c.b * c.a) / 255u;
            uint32_t a = ua + (255u - ua) * c.a / 255u;
            row[px] = a << 24 | r << 16 | g << 8 | b;
        }
    }
}

static void line(int width, int height, float x0, float y0, float x1, float y1, float thick, Rgba c)
{
    float dx = x1 - x0, dy = y1 - y0;
    float span = fabsf(dx) > fabsf(dy) ? fabsf(dx) : fabsf(dy);
    int steps = (int)ceilf(span);
    if (steps < 1) steps = 1;
    for (int i = 0; i <= steps; i++) {
        float t = (float)i / (float)steps;
        blend(width, height, x0 + dx * t - thick / 2, y0 + dy * t - thick / 2, thick, thick, c);
    }
}

/* Local change: the family's 5x7 font. A dot is a dot x dot square, written opaque (the colour over what is under
 * it, alpha 255, as the family's Canvas::Fill); a character is a 6-dot cell. */
static void fill_dot(int width, int height, float x, float y, float dot, Rgba c)
{
    int x0 = (int)x, y0 = (int)y, x1 = (int)(x + dot), y1 = (int)(y + dot);
    if (x0 < 0) x0 = 0;
    if (y0 < 0) y0 = 0;
    if (x1 > width) x1 = width;
    if (y1 > height) y1 = height;
    for (int py = y0; py < y1; py++)
        for (int px = x0; px < x1; px++) s_pixels[(size_t)py * (size_t)width + (size_t)px] = argb(with_alpha(c, 255));
}
static float text_width(const char *s, float dot) { return (float)strlen(s) * GEN_FONT5X7_CELL * dot; }
static void draw_chars(int width, int height, float x, float y, float dot, const char *s, Rgba c)
{
    for (; *s; ++s, x += GEN_FONT5X7_CELL * dot) {
        unsigned ch = (unsigned char)*s;
        if (ch < 32 || ch > 126) ch = '?';
        const uint8_t *g = gen_font5x7[ch - 32];
        for (int col = 0; col < 5; col++)
            for (int row = 0; row < 8; row++)
                if (g[col] & (1u << row)) fill_dot(width, height, x + col * dot, y + row * dot, dot, c);
    }
}

typedef struct { const char *name; char value[24]; const char *unit; Rgba colour; } Row;

static Rgba rate_colour(double v)
{
    return v >= s_target * 0.95 ? k_good : v >= s_target * 0.75 ? k_warn : k_bad;
}

const uint32_t *perf_overlay_draw(int out_height, int *width_out, int *height_out)
{
    /* The samples, oldest first */
    static float samples[HISTORY];
    static int frames[HISTORY];
    const size_t count = s_count, start = (s_next + HISTORY - count) % HISTORY;
    for (size_t i = 0; i < count; ++i) {
        samples[i] = (float)s_intervals[(start + i) % HISTORY];
        frames[i] = s_frames[(start + i) % HISTORY];
    }
    /* FPS over the last 60 frames; speed: guest frames run against the guest's rate */
    double sum = 0, run = 0;
    size_t recent = count < 60 ? count : 60;
    for (size_t i = count - recent; i < count; ++i) { sum += samples[i]; run += frames[i]; }
    double fps = sum > 0 ? (double)recent * 1000.0 / sum : 0.0;
    double speed = sum > 0 ? run * 1000.0 / sum / s_target * 100.0 : 100.0;
    double low = low_fps(0.01), low01 = low_fps(0.001);

    /* Sizes: Super3D's, in pixels at 1080 lines, scaled with the output */
    const float k = gen_ovl_card_scale(out_height);
    const float dot = (float)gen_ovl_card_dot(out_height);   /* the font's dot: 14 pixel capitals at 1080 lines */
    const float pad_x = 16 * k, pad_y = 12 * k, gap_x = 12 * k;
    const float line_h = GEN_FONT5X7_LINE * dot, graph_w = roundf(300 * k), graph_h = roundf(64 * k),
                hist_h = roundf(40 * k), radius = gen_ovl_card_radius(out_height);

    Row rows[12];
    int n = 0;
    rows[n] = (Row){"FPS", "", "", rate_colour(fps)};
    snprintf(rows[n++].value, sizeof rows[0].value, "%.0f", fps);
    if (fps > 0) {
        rows[n] = (Row){"Frame", "", "ms", k_text};
        snprintf(rows[n++].value, sizeof rows[0].value, "%.1f", 1000.0 / fps);
    }
    rows[n] = (Row){"1% low", "", "FPS", rate_colour(low)};
    snprintf(rows[n++].value, sizeof rows[0].value, "%.0f", low);
    rows[n] = (Row){"0.1% low", "", "FPS", rate_colour(low01)};
    snprintf(rows[n++].value, sizeof rows[0].value, "%.0f", low01);
    rows[n] = (Row){"Hitches", "", "/min", s_long_hitches ? k_bad : k_good};
    snprintf(rows[n++].value, sizeof rows[0].value, "%u", (unsigned)s_long_hitches);
    rows[n] = (Row){"Speed", "", "%", speed >= 97 ? k_text : k_warn};
    snprintf(rows[n++].value, sizeof rows[0].value, "%.0f", speed);
    rows[n] = (Row){"Sound", "", "ms", s_dry ? k_warn : s_audio_ms > 5 ? k_text : k_warn};
    snprintf(rows[n++].value, sizeof rows[0].value, "%.0f", s_audio_ms);
    if (s_dry) {
        rows[n] = (Row){"Dry", "", "times", k_warn};
        snprintf(rows[n++].value, sizeof rows[0].value, "%u", s_dry);
    }
    if (s_native >= 0) {   /* Local change */
        rows[n] = (Row){"Native", "", "%", k_text};
        snprintf(rows[n++].value, sizeof rows[0].value, "%.1f", s_native);
    }
    if (*s_pacing) {
        rows[n] = (Row){"Sync", "", "", k_dim};
        snprintf(rows[n++].value, sizeof rows[0].value, "%s", s_pacing);
    }
    if (*s_backend) {   /* Local change (SDL3, family standard rule 5): the rendering backend in use */
        rows[n] = (Row){"GPU", "", "", k_text};
        snprintf(rows[n++].value, sizeof rows[0].value, "%s", s_backend);
    }

    float name_w = 0, value_w = 0;
    for (int i = 0; i < n; i++) {
        float w = text_width(rows[i].name, dot);
        if (w > name_w) name_w = w;
        w = text_width(rows[i].value, dot);
        if (*rows[i].unit) w += 5 * k + text_width(rows[i].unit, dot);
        if (w > value_w) value_w = w;
    }
    const int graph = count > 1;
    float inner_w = name_w + gap_x + value_w;
    if (graph && graph_w > inner_w) inner_w = graph_w;
    const int width = (int)ceilf(2 * pad_x + inner_w);
    const int height = (int)ceilf(2 * pad_y + n * line_h + (graph ? 2 * k + 3 * k + graph_h + 6 * k + hist_h : 0));

    size_t need = (size_t)width * (size_t)height;
    if (need > s_pixels_cap) {
        uint32_t *p = (uint32_t *)realloc(s_pixels, need * sizeof *p);
        if (!p) return NULL;
        s_pixels = p;
        s_pixels_cap = need;
    }

    /* The card: rounded corners, at the menu's opacity (the text and the graph's lines stay as they are) */
    gen_ovl_card_back(s_pixels, width, height, radius, (uint32_t)(s_opacity * 255 / 100) << 24 | CARD_BACK);

    /* The readouts: name, value, unit (dim) */
    float y = pad_y + dot;   /* (room above for the font's two dots over the line, as the family's) */
    for (int i = 0; i < n; i++) {
        draw_chars(width, height, pad_x, y, dot, rows[i].name, k_accent2);
        const float vx = pad_x + name_w + gap_x;
        draw_chars(width, height, vx, y, dot, rows[i].value, rows[i].colour);
        if (*rows[i].unit) draw_chars(width, height, vx + text_width(rows[i].value, dot) + 5 * k, y, dot, rows[i].unit, k_dim);
        y += line_h;
    }

    if (graph) {
        /* The frame times, 0-50 ms, with lines at 16.7 and 33.3 ms */
        const float gx = pad_x, gy = y - dot + 2 * k;
        const float marks[2] = {16.7f, 33.3f};
        blend(width, height, gx, gy, graph_w, graph_h, with_alpha(k_white, 12));
        #define Y_OF(ms) (gy + graph_h - ((ms) / 50.0f < 0 ? 0 : (ms) / 50.0f > 1 ? 1 : (ms) / 50.0f) * graph_h)
        for (int m = 0; m < 2; m++) blend(width, height, gx, Y_OF(marks[m]), graph_w, 1, with_alpha(k_white, 36));
        const float dx = graph_w / (float)(HISTORY - 1);
        const float x0 = gx + graph_w - dx * (float)(count - 1);
        const float late = (float)(1000.0 / s_target * 1.05);
        for (size_t i = 0; i < count; ++i) {
            float x = x0 + dx * (float)i, top = Y_OF(samples[i]);
            Rgba c = samples[i] > 33.4f ? with_alpha(k_bad, 120)
                   : samples[i] > late ? with_alpha(k_warn, 90) : with_alpha(k_accent, 34);
            blend(width, height, x, top, dx + 0.5f, gy + graph_h - top, c);
        }
        float thick = roundf(1.5f * k);
        if (thick < 1) thick = 1;
        for (size_t i = 1; i < count; ++i)
            line(width, height, x0 + dx * (float)(i - 1), Y_OF(samples[i - 1]), x0 + dx * (float)i,
                 Y_OF(samples[i]), thick, with_alpha(k_accent, 230));
        #undef Y_OF

        /* The last minute's frame times: 50 bars of 1 ms (the last takes all
         * slower frames), on a log scale so a handful of slow frames still
         * shows beside thousands of good ones */
        const float hy = gy + graph_h + 6 * k;
        blend(width, height, gx, hy, graph_w, hist_h, with_alpha(k_white, 12));
        uint32_t bars[BARS] = {0};
        for (int b = 0; b < BINS; b++) bars[b / 10 < BARS ? b / 10 : BARS - 1] += s_bins[b];
        const float top = (float)log1p((double)(s_long_count ? s_long_count : 1));
        const float bw = graph_w / BARS;
        for (int i = 0; i < BARS; i++) {
            if (!bars[i]) continue;
            float h = hist_h * (float)log1p((double)bars[i]) / top;
            if (h < 1) h = 1;
            float ms = (float)i + 0.5f;
            Rgba c = ms > hitch_ms() ? k_bad : ms > late ? k_warn : k_accent;
            blend(width, height, gx + bw * (float)i, hy + hist_h - h, bw - 1 > 1 ? bw - 1 : 1, h, with_alpha(c, 200));
        }
        for (int m = 0; m < 2; m++)
            blend(width, height, gx + graph_w * marks[m] / 50.0f, hy, 1, hist_h, with_alpha(k_white, 60));
    }
    *width_out = width;
    *height_out = height;
    return s_pixels;
}
