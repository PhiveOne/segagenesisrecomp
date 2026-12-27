/* genesis_display.h - the window's renderer and the display shader.
 *
 * Local change (2026-12-24, C:\agent\SDL3_UPGRADE.md, "Family rendering standard"): the recomp family's renderer
 * chain and pcenginerecomp's display shader for this runner. The renderer is made over an SDL_GPU device, Vulkan
 * first and Direct3D 12 next (SDL_CreateGPURenderer), so the shader can be switched on and off without a new
 * renderer; without either API the 2D renderer chain (Vulkan, Direct3D 12, SDL's default) runs with no shader.
 * A resolution scale above 1 (Graphics > Resolution scale) is the player's choice of the OpenGL renderer the
 * internal-resolution path needs (genesis_hd_gpu.c); it has no shader. Every step is logged on stderr.
 *
 * The shader (video/shaders/display.hlsl, compiled into genesis_display_shader.h) and the two picture effects
 * below are pcenginerecomp's (MIT, Copyright (c) 2026 Carl Prewitt Jr. and PC Engine Recomp contributors;
 * licenses/pcenginerecomp-MIT.md), written here in C as the family's runners have them. */
#ifndef GENESIS_DISPLAY_H
#define GENESIS_DISPLAY_H

#include <stddef.h>
#include <stdint.h>
#include "sdl_compat3.h"

#ifdef __cplusplus
extern "C" {
#endif

/* Graphics > Shader and its Shader settings page (settings.ini [video]): pcenginerecomp's keys and defaults */
typedef struct GenesisShaderSettings {
    int shader;                 /* 0 off, 1 sharp, 2 CRT, 3 smooth, 4 LCD, 5 mono, 6 CRT mask */
    int scanline, mask, grid, vignette;    /* 0-100: 24, 22, 26, 8 */
    int brightness, saturation;             /* 0-200: 100, 100 */
    int softness, persistence;              /* 0-100: 0, 0 (picture effects, before upload) */
} GenesisShaderSettings;

/* A renderer to try in this run (main.c: --vulkan, --d3d, --d3d11, --opengl), by SDL's name; NULL: the usual order.
 * Set before the renderer is made. */
extern const char *genesis_display_wanted;
/* The window's renderer: see above. vsync: present on the display's refresh. hd_scale > 1: OpenGL. */
SDL_Renderer *genesis_display_create_renderer(SDL_Window *window, int vsync, unsigned hd_scale);
void genesis_display_destroy(SDL_Renderer *renderer);
/* The backend in use, for the performance overlay's GPU row and the log: the SDL_GPU driver ("vulkan",
 * "direct3d12") with the GPU renderer, else the 2D renderer's name. */
const char *genesis_display_backend(void);
/* 1 when the renderer can run the display shader (an SDL_GPU device and the shader made on it) */
int genesis_display_shader_ready(void);
/* The settings in use; called at start and whenever a Graphics row changes */
void genesis_display_configure(const GenesisShaderSettings *settings);
/* Around the drawing of the game's picture: the shader on (when one is chosen) and off again */
void genesis_display_begin(SDL_Renderer *renderer);
void genesis_display_end(SDL_Renderer *renderer);
/* Softness and Persistence on a frame before it is uploaded: returns `pixels` itself when both are off, else a
 * buffer of the same stride (32-bit pixels) holding the frame with the effects. */
const uint32_t *genesis_display_effects(const uint32_t *pixels, int width, int height, int stride);
/* After a load, rewind or reset the persistence trail starts again */
void genesis_display_effects_forget(void);

#ifdef __cplusplus
}
#endif
#endif
