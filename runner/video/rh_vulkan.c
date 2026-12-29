/* rh_vulkan.c - short presentation on Vulkan (rh_vulkan.h).
 *
 * SDL's Vulkan renderer asks for two images more than the driver needs, and with vsync on (FIFO) every spare image is a
 * finished frame that waits its turn: the picture, and the player's input in it, comes that many refreshes late. SDL has
 * no setting for it (its Direct3D renderers ask DXGI for a latency of one frame).
 *
 * SDL takes its Vulkan functions from the library SDL_HINT_VULKAN_LIBRARY names, by one export, vkGetInstanceProcAddr.
 * The hint names this program, which exports that function: everything is the system's vulkan-1.dll but five functions.
 * vkCreateDevice adds VK_KHR_present_id and VK_KHR_present_wait where the driver has them; vkQueuePresentKHR numbers each
 * frame and, with vsync on, returns when that frame is shown (or an earlier one, for a game whose work needs the time). Without those extensions the swap chain gets the fewest
 * images the driver takes. It holds for both of SDL's Vulkan renderers (the plain one, and SDL_GPU's for the display
 * shader), and SDL3.dll stays as it is released.
 *
 * License: written by the owner of the recomp family's runners, where it is GPL-3.0-or-later; its author provides it here
 * under this project's license (LICENSE.md), as video/genesis_display.c. The few Vulkan declarations are the API's, named Rh*. */
#include "rh_vulkan.h"

#ifdef _WIN32
#define WIN32_LEAN_AND_MEAN
#include <windows.h>

#include <SDL3/SDL.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define VKAPI __stdcall
typedef void(VKAPI *RhVkProc)(void);
typedef RhVkProc(VKAPI *RhGetProc)(void *object, const char *name);

enum {
    ST_DEVICE_CREATE_INFO = 3,
    ST_PRESENT_ID = 1000294000,
    ST_PRESENT_ID_FEATURES = 1000294001,
    ST_PRESENT_WAIT_FEATURES = 1000248000,
    VK_OK = 0,
    VK_IS_TIMEOUT = 2,
    VK_IS_SUBOPTIMAL = 1000001003,
    MODE_FIFO = 2,
    MODE_FIFO_RELAXED = 3
};

typedef struct { char name[256]; uint32_t version; } RhExtension;
typedef struct { int32_t type; void *next; uint32_t on; } RhFeature;
typedef struct {
    int32_t type; const void *next; uint32_t flags, queues; const void *queue_infos;
    uint32_t layers; const char *const *layer_names;
    uint32_t extensions; const char *const *extension_names; const void *features;
} RhDeviceInfo;
typedef struct {
    int32_t type; const void *next; uint32_t flags; uint64_t surface; uint32_t min_images; int32_t format, colors;
    uint32_t width, height, layers, usage; int32_t sharing; uint32_t families; const uint32_t *family;
    int32_t transform, alpha, mode; uint32_t clipped; uint64_t old;
} RhSwapchainInfo;
typedef struct {
    int32_t type; const void *next; uint32_t waits; const uint64_t *wait; uint32_t swapchains; const uint64_t *swapchain;
    const uint32_t *image; int32_t *results;
} RhPresentInfo;
typedef struct { int32_t type; const void *next; uint32_t count; const uint64_t *ids; } RhPresentId;

typedef int32_t(VKAPI *CreateDeviceFn)(void *, const RhDeviceInfo *, const void *, void **);
typedef int32_t(VKAPI *DeviceExtensionsFn)(void *, const char *, uint32_t *, RhExtension *);
typedef int32_t(VKAPI *SurfaceCapsFn)(void *, uint64_t, uint32_t *);
typedef int32_t(VKAPI *CreateSwapchainFn)(void *, const RhSwapchainInfo *, const void *, uint64_t *);
typedef int32_t(VKAPI *PresentFn)(void *, const RhPresentInfo *);
typedef int32_t(VKAPI *WaitFn)(void *, uint64_t, uint64_t, uint64_t);

static RhGetProc s_instance_proc, s_device_proc;
static CreateDeviceFn s_create_device;
static CreateSwapchainFn s_create_swapchain;
static PresentFn s_present;
static WaitFn s_wait; /* NULL: the driver has no VK_KHR_present_wait */
static void *s_instance, *s_physical, *s_device;
static uint64_t s_swapchain, s_id; /* the one window's */
static int s_fifo, s_timeouts, s_skip, s_waiting;

/* A hidden or covered window's frames may never be shown: after a few in a row, a second or so without waiting */
#define WAIT_NS 50000000ull /* (longer than a refresh of any display; under the 100 ms some runners take for a stall) */
#define MAX_TIMEOUTS 3
#define SKIP_FRAMES 60

static int has_present_wait(void *physical) {
    DeviceExtensionsFn list = (DeviceExtensionsFn)(void *)s_instance_proc(s_instance, "vkEnumerateDeviceExtensionProperties");
    uint32_t n = 0;
    if (!list || list(physical, NULL, &n, NULL) != VK_OK || !n) return 0;
    RhExtension *e = (RhExtension *)calloc(n, sizeof *e);
    int found = 0;
    if (e && list(physical, NULL, &n, e) >= VK_OK)
        for (uint32_t i = 0; i < n; i++)
            found |= !strcmp(e[i].name, "VK_KHR_present_id") ? 1 : !strcmp(e[i].name, "VK_KHR_present_wait") ? 2 : 0;
    free(e);
    return found == 3;
}

static int32_t VKAPI create_device(void *physical, const RhDeviceInfo *info, const void *alloc, void **device) {
    int32_t r = -1;
    int waits = 0;
    const char **names = has_present_wait(physical) ? (const char **)calloc(info->extensions + 2u, sizeof *names) : NULL;
    if (names) {
        RhFeature wait = {ST_PRESENT_WAIT_FEATURES, (void *)info->next, 1}, id = {ST_PRESENT_ID_FEATURES, &wait, 1};
        RhDeviceInfo more = *info;
        if (info->extensions) memcpy(names, info->extension_names, info->extensions * sizeof *names);
        names[more.extensions++] = "VK_KHR_present_id";
        names[more.extensions++] = "VK_KHR_present_wait";
        more.extension_names = names;
        more.next = &id;
        r = s_create_device(physical, &more, alloc, device);
        waits = r == VK_OK;
        free(names);
    }
    if (!waits) r = s_create_device(physical, info, alloc, device); /* (as SDL asked) */
    if (r != VK_OK) return r;
    s_physical = physical, s_device = *device, s_swapchain = 0, s_wait = NULL;
    if (waits) s_wait = (WaitFn)(void *)s_device_proc(s_device, "vkWaitForPresentKHR");
    fprintf(stderr, "[pacing] Vulkan: %s\n", s_wait ? "each frame waits to be shown (present_wait)"
                                                    : "no present_wait; the fewest swap chain images");
    return r;
}

static int32_t VKAPI create_swapchain(void *device, const RhSwapchainInfo *info, const void *alloc, uint64_t *swapchain) {
    RhSwapchainInfo mine = *info;
    const int fifo = info->mode == MODE_FIFO || info->mode == MODE_FIFO_RELAXED;
    if (fifo && !s_wait) {
        SurfaceCapsFn caps = (SurfaceCapsFn)(void *)s_instance_proc(s_instance, "vkGetPhysicalDeviceSurfaceCapabilitiesKHR");
        uint32_t c[32] = {0}; /* (VkSurfaceCapabilitiesKHR, 52 bytes; minImageCount is its first) */
        if (caps && caps(s_physical, info->surface, c) == VK_OK && c[0] >= 2 && c[0] < mine.min_images) mine.min_images = c[0];
    }
    const int32_t r = s_create_swapchain(device, &mine, alloc, swapchain);
    s_swapchain = r == VK_OK ? *swapchain : 0;
    s_fifo = fifo, s_id = 0, s_timeouts = s_skip = 0;
    return r;
}

static int32_t VKAPI present(void *queue, const RhPresentInfo *info) {
    if (!s_wait || !s_fifo || info->swapchains != 1 || info->swapchain[0] != s_swapchain) return s_present(queue, info);
    const uint64_t id = ++s_id;
    const RhPresentId numbered = {ST_PRESENT_ID, info->next, 1, &id};
    RhPresentInfo mine = *info;
    mine.next = &numbered;
    const int32_t r = s_present(queue, &mine);
    if (r != VK_OK && r != VK_IS_SUBOPTIMAL) return r;
    if (s_skip > 0) {
        s_skip--;
    } else if (id <= (uint64_t)s_waiting) {
        /* (the first ones: none before them to wait for) */
    } else if (s_wait(s_device, s_swapchain, id - (uint64_t)s_waiting, WAIT_NS) == VK_IS_TIMEOUT) {
        if (++s_timeouts >= MAX_TIMEOUTS) s_skip = SKIP_FRAMES, s_timeouts = 0;
    } else {
        s_timeouts = 0; /* (shown; an error is the next acquire's to report) */
    }
    return r;
}

/* The functions replaced, asked for by either way SDL looks them up */
static RhVkProc replaced(const char *name, RhVkProc real) {
    if (!real) return NULL;
    if (!strcmp(name, "vkCreateSwapchainKHR")) return s_create_swapchain = (CreateSwapchainFn)(void *)real, (RhVkProc)(void *)create_swapchain;
    if (!strcmp(name, "vkQueuePresentKHR")) return s_present = (PresentFn)(void *)real, (RhVkProc)(void *)present;
    return real;
}

static RhVkProc VKAPI device_proc(void *device, const char *name) {
    return s_device_proc ? replaced(name, s_device_proc(device, name)) : NULL;
}

#ifdef RH_VULKAN_NO_EXPORT
#define vkGetInstanceProcAddr rh_instance_proc
static
#else
#ifdef __cplusplus
extern "C"
#endif
__declspec(dllexport)
#endif
RhVkProc VKAPI vkGetInstanceProcAddr(void *instance, const char *name) {
    if (!s_instance_proc || !name) return NULL;
    RhVkProc real = s_instance_proc(instance, name);
    if (instance) s_instance = instance;
    if (!strcmp(name, "vkGetInstanceProcAddr")) return (RhVkProc)(void *)vkGetInstanceProcAddr;
    if (!real) return NULL;
    if (!strcmp(name, "vkCreateDevice")) {
        s_create_device = (CreateDeviceFn)(void *)real;
        if (!s_device_proc) s_device_proc = (RhGetProc)(void *)s_instance_proc(instance, "vkGetDeviceProcAddr");
        return s_device_proc ? (RhVkProc)(void *)create_device : real;
    }
    if (!strcmp(name, "vkGetDeviceProcAddr")) return s_device_proc = (RhGetProc)(void *)real, (RhVkProc)(void *)device_proc;
    return replaced(name, real);
}

static int queue_kept(void) {
    const char *queue = getenv("RH_VULKAN_QUEUE");
    return queue && atoi(queue);
}

void *rh_vulkan_wrap(void *real) {
    if (!real || real == (void *)vkGetInstanceProcAddr || queue_kept()) return real;
    s_instance_proc = (RhGetProc)real;
    return (void *)vkGetInstanceProcAddr;
}

#ifdef RH_VULKAN_NO_EXPORT
void rh_vulkan_install(void) {}
#else
void rh_vulkan_install(void) {
    const char *given = SDL_GetHint(SDL_HINT_VULKAN_LIBRARY);
    if (s_instance_proc || (given && *given) || queue_kept()) return;
    HMODULE vulkan = LoadLibraryW(L"vulkan-1.dll"); /* (kept for the process) */
    s_instance_proc = vulkan ? (RhGetProc)(void *)GetProcAddress(vulkan, "vkGetInstanceProcAddr") : NULL;
    if (!s_instance_proc) return;
    wchar_t wide[2048];
    char path[1024]; /* (SDL keeps at most this much of a library's path) */
    const DWORD n = GetModuleFileNameW(NULL, wide, SDL_arraysize(wide));
    if (n && n < SDL_arraysize(wide) && WideCharToMultiByte(CP_UTF8, 0, wide, -1, path, sizeof path, NULL, NULL) &&
        GetProcAddress(GetModuleHandleW(NULL), "vkGetInstanceProcAddr"))
        SDL_SetHint(SDL_HINT_VULKAN_LIBRARY, path);
}
#endif

void rh_vulkan_waiting(int frames) { s_waiting = frames < 0 ? 0 : frames; }

#else
void rh_vulkan_install(void) {}
void *rh_vulkan_wrap(void *real) { return real; }
void rh_vulkan_waiting(int frames) { (void)frames; }
#endif

void rh_vulkan_pace(double work, double frame, double refresh, int lock) {
    int frames = 0;
    if (refresh > 0 && !lock && refresh < frame * 0.98) {
        frames = 1; /* (a timer slower than the display: nothing piles up, and the wait must not eat into the work) */
    } else if (refresh > 0) {
        const int most = lock > 2 ? lock - 1 : 1;
        while (frames < most && work + 1.5 > refresh * (frames + 1)) frames++;
    }
    rh_vulkan_waiting(frames);
}
