/* genesis_display.c - the window's renderer and the display shader: see genesis_display.h.
 *
 * Local change (2026-12-24, C:\agent\SDL3_UPGRADE.md, "Family rendering standard"): the renderer chain
 * follows PhiveOne's own SDL3 runner. That runner is published elsewhere under the GPL; its author provides the code in
 * this file under this project's license (LICENSE.md, with PERMISSIONS.md). The shader and the picture effects are from
 * pcenginerecomp (MIT, licenses/pcenginerecomp-MIT.md).
 *
 * Unlike the family's runners, this renderer stays the same when the shader is switched: the game's textures, the
 * menus' panels and the HD path are all made on it, so it is always the GPU renderer when there is a GPU device,
 * and the shader is only a render state set around the game's picture. */
#include "genesis_display.h"
#include "genesis_display_shader.h"
#include "genesis_hd_gpu.h"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static SDL_GPUDevice *s_gpu;
static SDL_GPUShader *s_shader;
static SDL_GPURenderState *s_state;
static char s_backend[32];
static GenesisShaderSettings s_set;

static int pct(int v, int hi) { return v < 0 ? 0 : v > hi ? hi : v; }

static void set_backend(const char *name)
{
    snprintf(s_backend, sizeof s_backend, "%s", name && *name ? name : "?");
}

/* The shader on the GPU device: SPIR-V for Vulkan, DXIL for Direct3D 12 (the same picture) */
static void make_shader(SDL_Renderer *renderer)
{
    const int spirv = (SDL_GetGPUShaderFormats(s_gpu) & SDL_GPU_SHADERFORMAT_SPIRV) != 0;
    SDL_GPUShaderCreateInfo d;
    SDL_zero(d);
    d.code = (const Uint8 *)(spirv ? (const void *)genesis_display_shader_spirv : (const void *)genesis_display_shader_dxil);
    d.code_size = spirv ? sizeof genesis_display_shader_spirv : sizeof genesis_display_shader_dxil;
    d.entrypoint = "main";
    d.format = spirv ? SDL_GPU_SHADERFORMAT_SPIRV : SDL_GPU_SHADERFORMAT_DXIL;
    d.stage = SDL_GPU_SHADERSTAGE_FRAGMENT;
    d.num_samplers = 1;
    d.num_uniform_buffers = 1;
    s_shader = SDL_CreateGPUShader(s_gpu, &d);
    if (s_shader) {
        SDL_GPURenderStateCreateInfo st;
        SDL_zero(st);
        st.fragment_shader = s_shader;
        s_state = SDL_CreateGPURenderState(renderer, &st);
    }
    if (!s_state) fprintf(stderr, "[VIDEO] display shader: not made (%s); Graphics > Shader is off\n", SDL_GetError());
}

/* Vulkan first, Direct3D 12 next, SDL's default pick last — never failing to start over a missing GPU API */
const char *genesis_display_wanted;
SDL_Renderer *genesis_display_create_renderer(SDL_Window *window, int vsync, unsigned hd_scale)
{
    const char *kDrivers[] = {"vulkan", "direct3d12", NULL};
    SDL_Renderer *renderer = NULL;
    const char *wanted = genesis_display_wanted;
    s_backend[0] = 0;
    if (wanted && !strcmp(wanted, kDrivers[1])) {
        kDrivers[1] = kDrivers[0]; /* Direct3D 12 before Vulkan */
        kDrivers[0] = wanted;
    }
    const int wanted_plain = wanted && strcmp(wanted, kDrivers[0]) != 0; /* no GPU device, so no shader */
    if (hd_scale > 1 && (!wanted || !strcmp(wanted, "opengl"))) {
        /* (the player's choice: Graphics > Resolution scale above 1 draws through OpenGL; no shader there) */
        renderer = genesis_hd_create_renderer(window, 0, hd_scale);
        if (renderer) {
            set_backend(SDL_GetRendererName(renderer));
            fprintf(stderr, "[VIDEO] renderer %s (resolution scale %u: OpenGL wanted)\n", s_backend, hd_scale);
        } else {
            fprintf(stderr, "[VIDEO] resolution scale %u: no OpenGL renderer (%s); the standard chain instead\n",
                    hd_scale, SDL_GetError());
        }
    }
    if (!renderer && wanted_plain) {
        renderer = SDL_CreateRenderer(window, wanted);
        if (renderer) set_backend(SDL_GetRendererName(renderer));
        fprintf(stderr, "[VIDEO] renderer %s asked for: %s\n", wanted, renderer ? "in use" : SDL_GetError());
    }
    const char *asked = wanted ? NULL : getenv("SDL_RENDER_DRIVER");
    if (!renderer && asked && *asked) {
        /* (the environment names a renderer, as the headless refine run does: SDL's own pick honours it) */
        renderer = SDL_CreateRenderer(window, NULL);
        if (renderer) {
            set_backend(SDL_GetRendererName(renderer));
            fprintf(stderr, "[VIDEO] SDL_RENDER_DRIVER=%s: renderer %s\n", asked, s_backend);
        }
    }
    for (int i = 0; !renderer && kDrivers[i]; i++) {
        s_gpu = SDL_CreateGPUDevice(SDL_GPU_SHADERFORMAT_SPIRV | SDL_GPU_SHADERFORMAT_DXIL, false, kDrivers[i]);
        if (!s_gpu) {
            fprintf(stderr, "[VIDEO] no %s GPU device (%s)\n", kDrivers[i], SDL_GetError());
            continue;
        }
        renderer = SDL_CreateGPURenderer(s_gpu, window);
        if (!renderer) {
            fprintf(stderr, "[VIDEO] no %s GPU renderer (%s)\n", kDrivers[i], SDL_GetError());
            SDL_DestroyGPUDevice(s_gpu);
            s_gpu = NULL;
            continue;
        }
        set_backend(SDL_GetGPUDeviceDriver(s_gpu));   /* (the GPU renderer calls itself "gpu") */
        make_shader(renderer);
    }
    for (int i = 0; !renderer && kDrivers[i]; i++) {
        renderer = SDL_CreateRenderer(window, kDrivers[i]);
        if (!renderer) fprintf(stderr, "[VIDEO] no %s renderer (%s)\n", kDrivers[i], SDL_GetError());
        else set_backend(SDL_GetRendererName(renderer));
    }
    if (!renderer) {
        renderer = SDL_CreateRenderer(window, NULL);   /* SDL's default pick */
        if (renderer) {
            set_backend(SDL_GetRendererName(renderer));
            fprintf(stderr, "[VIDEO] neither Vulkan nor Direct3D 12 available; SDL's default renderer %s\n", s_backend);
        }
    }
    if (!renderer) return NULL;
    if (!SDL_SetRenderVSync(renderer, vsync ? 1 : 0) && vsync)
        fprintf(stderr, "[VIDEO] vsync not available on %s (%s)\n", s_backend, SDL_GetError());
    genesis_display_configure(&s_set);
    return renderer;
}

void genesis_display_destroy(SDL_Renderer *renderer)
{
    if (s_gpu && renderer) {
        SDL_FlushRenderer(renderer);
        SDL_WaitForGPUIdle(s_gpu);
    }
    if (s_state) SDL_DestroyGPURenderState(s_state);
    if (s_shader) SDL_ReleaseGPUShader(s_gpu, s_shader);
    s_state = NULL, s_shader = NULL;
    if (renderer) SDL_DestroyRenderer(renderer);
    if (s_gpu) SDL_DestroyGPUDevice(s_gpu);
    s_gpu = NULL;
}

const char *genesis_display_backend(void) { return s_backend[0] ? s_backend : "?"; }
int genesis_display_shader_ready(void) { return s_state != NULL; }

/* The shader's Presentation constants (display.hlsl): what it does, the strengths, then brightness and saturation,
 * as pcenginerecomp's desktop.cpp sets them */
void genesis_display_configure(const GenesisShaderSettings *settings)
{
    if (settings != &s_set) s_set = *settings;
    if (!s_state) return;
    const int e = s_set.shader;
    const float u[12] = {(e == 2 || e == 6) ? 1.0f : 0.0f,
                         e == 3 ? 1.0f : 0.0f,
                         e == 4 ? 1.0f : 0.0f,
                         e == 5 ? 1.0f : e == 6 ? 2.0f : 0.0f,
                         pct(s_set.scanline, 100) / 100.0f,
                         pct(s_set.mask, 100) / 100.0f,
                         pct(s_set.grid, 100) / 100.0f,
                         pct(s_set.vignette, 100) / 100.0f,
                         pct(s_set.brightness, 200) / 100.0f,
                         pct(s_set.saturation, 200) / 100.0f,
                         0.0f,
                         0.0f};
    if (!SDL_SetGPURenderStateFragmentUniforms(s_state, 0, u, sizeof u))
        fprintf(stderr, "[VIDEO] display shader: uniforms not set (%s)\n", SDL_GetError());
}

void genesis_display_begin(SDL_Renderer *renderer)
{
    if (s_state && s_set.shader > 0) SDL_SetGPURenderState(renderer, s_state);
}
void genesis_display_end(SDL_Renderer *renderer)
{
    if (s_state && s_set.shader > 0) SDL_SetGPURenderState(renderer, NULL);
}

/* Shader settings > Softness and Persistence: pcenginerecomp's host-only picture effects (presentation_effects.hpp)
 * on the frame before it is uploaded — an edge-clamped [1,2,1]/4 blur across each line mixed in by Softness, and the
 * last shown frame kept at Persistence of its brightness wherever it is brighter. No machine state is read or
 * changed: save states, rewind pictures, hashes and captures are the machine's. */
static uint32_t *s_fx;
static int s_fx_w, s_fx_h, s_fx_stride, s_fx_have;
void genesis_display_effects_forget(void) { s_fx_have = 0; }
const uint32_t *genesis_display_effects(const uint32_t *px, int w, int h, int stride)
{
    const int soft = pct(s_set.softness, 100), keep = pct(s_set.persistence, 100);
    if ((!soft && !keep) || w <= 0 || h <= 0 || stride < w) {
        s_fx_have = 0;
        return px;
    }
    if (!s_fx || w != s_fx_w || h != s_fx_h || stride != s_fx_stride) {
        uint32_t *grown = (uint32_t *)realloc(s_fx, (size_t)stride * h * 4);
        if (!grown) return px;
        s_fx = grown, s_fx_w = w, s_fx_h = h, s_fx_stride = stride, s_fx_have = 0;
    }
    for (int y = 0; y < h; y++) {
        const uint32_t *row = px + (size_t)y * stride;
        uint32_t *out = s_fx + (size_t)y * stride;
        for (int x = 0; x < w; x++) {
            const uint32_t c = row[x], l = row[x ? x - 1 : x], r = row[x + 1 < w ? x + 1 : x];
            uint32_t res = 0xFF000000u;
            for (int sh = 0; sh < 24; sh += 8) {
                const unsigned v = (c >> sh) & 255, blur = (((l >> sh) & 255) + 2 * v + ((r >> sh) & 255) + 2) / 4;
                unsigned o = (v * (unsigned)(100 - soft) + blur * (unsigned)soft + 50) / 100;
                if (keep && s_fx_have) {
                    const unsigned t = ((out[x] >> sh) & 255) * (unsigned)keep / 100;
                    if (t > o) o = t;
                }
                res |= (uint32_t)o << sh;
            }
            out[x] = res;
        }
    }
    s_fx_have = 1;
    return s_fx;
}
