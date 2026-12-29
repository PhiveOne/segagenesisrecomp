/* rh_vulkan.h - short presentation on Vulkan: with vsync on, a frame is on the screen before the next one is begun
 * (rh_vulkan.c says how).
 *
 * License: written by the owner of the recomp family's runners, where it is GPL-3.0-or-later; its author provides it here
 * under this project's license (LICENSE.md), as video/genesis_display.c. */
#pragma once

#ifdef __cplusplus
extern "C" {
#endif

/* Before the first window or renderer. Does nothing where Vulkan is missing, or where SDL_VULKAN_LIBRARY names another
 * library. RH_VULKAN_QUEUE=1 in the environment leaves SDL's own queue, to compare. */
void rh_vulkan_install(void);

/* For a program that calls Vulkan itself, from SDL's vkGetInstanceProcAddr: gives the one to use in its place (or the same).
 * Built with RH_VULKAN_NO_EXPORT where the program has that name for itself; rh_vulkan_install then does nothing. */
void *rh_vulkan_wrap(void *get_instance_proc_addr);

/* How many frames may wait to be shown: none (as it starts) gives the least lag, but then a frame's work must fit in one
 * refresh of the display. More work than that gets the refreshes it needs. Any time, from the thread that presents. */
void rh_vulkan_waiting(int frames);

/* The same, worked out: the milliseconds of a frame's work, input to picture; of a frame; of a refresh (0: not known);
 * and the refreshes a frame is shown for when the display paces the game (0: a timer does). */
void rh_vulkan_pace(double work, double frame, double refresh, int lock);

#ifdef __cplusplus
}
#endif
