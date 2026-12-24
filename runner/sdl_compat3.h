/* sdl_compat3.h - the runner's SDL2-era calls on SDL3 (Local change, 2026-12-24: SDL3 migration,
 * C:\agent\SDL3_UPGRADE.md).
 *
 * The runner was written against SDL2. This header includes SDL3 and gives the runner the small set of
 * SDL2 names it uses, with SDL2's meanings: functions that SDL2 declared as returning 0 on success
 * return 0 on success here too (SDL3 returns true), so no call site changes its checks. Renamed types
 * and constants are plain aliases. What cannot be wrapped (event field names, window events, the
 * audio device, renderer creation) is ported where it is used. SDL3 3.4.20 or later.
 *
 * Every wrapper first #undefs the old name: SDL3's SDL_oldnames.h maps many of them to *_renamed_*
 * markers that would otherwise stop the build. */
#ifndef GENESIS_SDL_COMPAT3_H
#define GENESIS_SDL_COMPAT3_H

#include <stdlib.h>   /* (SDL2's SDL.h brought these in; SDL3's does not promise them) */
#include <string.h>
#include <SDL3/SDL.h>
#include <string.h>

#ifdef __cplusplus
extern "C" {
#endif

/* ---- plain renames: types, constants ------------------------------------------------------------ */
#undef SDL_mutex
#define SDL_mutex SDL_Mutex
#undef SDL_cond
#define SDL_cond SDL_Condition
#undef SDL_RWops
#define SDL_RWops SDL_IOStream
#undef SDL_GameController
#define SDL_GameController SDL_Gamepad
#undef SDL_GameControllerButton
#define SDL_GameControllerButton SDL_GamepadButton
#undef SDL_GameControllerAxis
#define SDL_GameControllerAxis SDL_GamepadAxis
#undef SDL_bool
#define SDL_bool bool
#undef SDL_TRUE
#define SDL_TRUE true
#undef SDL_FALSE
#define SDL_FALSE false
#undef SDL_ScaleModeNearest
#define SDL_ScaleModeNearest SDL_SCALEMODE_NEAREST
#undef SDL_ScaleModeLinear
#define SDL_ScaleModeLinear SDL_SCALEMODE_LINEAR
#undef SDL_ENABLE
#define SDL_ENABLE 1
#undef SDL_DISABLE
#define SDL_DISABLE 0

/* buttons and axes: the same numbers in SDL2 (positional, labels off) and SDL3 */
#undef SDL_CONTROLLER_BUTTON_A
#define SDL_CONTROLLER_BUTTON_A SDL_GAMEPAD_BUTTON_SOUTH
#undef SDL_CONTROLLER_BUTTON_B
#define SDL_CONTROLLER_BUTTON_B SDL_GAMEPAD_BUTTON_EAST
#undef SDL_CONTROLLER_BUTTON_X
#define SDL_CONTROLLER_BUTTON_X SDL_GAMEPAD_BUTTON_WEST
#undef SDL_CONTROLLER_BUTTON_Y
#define SDL_CONTROLLER_BUTTON_Y SDL_GAMEPAD_BUTTON_NORTH
#undef SDL_CONTROLLER_BUTTON_BACK
#define SDL_CONTROLLER_BUTTON_BACK SDL_GAMEPAD_BUTTON_BACK
#undef SDL_CONTROLLER_BUTTON_GUIDE
#define SDL_CONTROLLER_BUTTON_GUIDE SDL_GAMEPAD_BUTTON_GUIDE
#undef SDL_CONTROLLER_BUTTON_START
#define SDL_CONTROLLER_BUTTON_START SDL_GAMEPAD_BUTTON_START
#undef SDL_CONTROLLER_BUTTON_LEFTSTICK
#define SDL_CONTROLLER_BUTTON_LEFTSTICK SDL_GAMEPAD_BUTTON_LEFT_STICK
#undef SDL_CONTROLLER_BUTTON_RIGHTSTICK
#define SDL_CONTROLLER_BUTTON_RIGHTSTICK SDL_GAMEPAD_BUTTON_RIGHT_STICK
#undef SDL_CONTROLLER_BUTTON_LEFTSHOULDER
#define SDL_CONTROLLER_BUTTON_LEFTSHOULDER SDL_GAMEPAD_BUTTON_LEFT_SHOULDER
#undef SDL_CONTROLLER_BUTTON_RIGHTSHOULDER
#define SDL_CONTROLLER_BUTTON_RIGHTSHOULDER SDL_GAMEPAD_BUTTON_RIGHT_SHOULDER
#undef SDL_CONTROLLER_BUTTON_DPAD_UP
#define SDL_CONTROLLER_BUTTON_DPAD_UP SDL_GAMEPAD_BUTTON_DPAD_UP
#undef SDL_CONTROLLER_BUTTON_DPAD_DOWN
#define SDL_CONTROLLER_BUTTON_DPAD_DOWN SDL_GAMEPAD_BUTTON_DPAD_DOWN
#undef SDL_CONTROLLER_BUTTON_DPAD_LEFT
#define SDL_CONTROLLER_BUTTON_DPAD_LEFT SDL_GAMEPAD_BUTTON_DPAD_LEFT
#undef SDL_CONTROLLER_BUTTON_DPAD_RIGHT
#define SDL_CONTROLLER_BUTTON_DPAD_RIGHT SDL_GAMEPAD_BUTTON_DPAD_RIGHT
#undef SDL_CONTROLLER_BUTTON_MISC1
#define SDL_CONTROLLER_BUTTON_MISC1 SDL_GAMEPAD_BUTTON_MISC1
#undef SDL_CONTROLLER_BUTTON_PADDLE1
#define SDL_CONTROLLER_BUTTON_PADDLE1 SDL_GAMEPAD_BUTTON_RIGHT_PADDLE1
#undef SDL_CONTROLLER_BUTTON_PADDLE2
#define SDL_CONTROLLER_BUTTON_PADDLE2 SDL_GAMEPAD_BUTTON_LEFT_PADDLE1
#undef SDL_CONTROLLER_BUTTON_PADDLE3
#define SDL_CONTROLLER_BUTTON_PADDLE3 SDL_GAMEPAD_BUTTON_RIGHT_PADDLE2
#undef SDL_CONTROLLER_BUTTON_PADDLE4
#define SDL_CONTROLLER_BUTTON_PADDLE4 SDL_GAMEPAD_BUTTON_LEFT_PADDLE2
#undef SDL_CONTROLLER_BUTTON_TOUCHPAD
#define SDL_CONTROLLER_BUTTON_TOUCHPAD SDL_GAMEPAD_BUTTON_TOUCHPAD
/* SDL2's count (21): the runner's tables and settings.ini stop at SDL2's buttons */
#undef SDL_CONTROLLER_BUTTON_MAX
#define SDL_CONTROLLER_BUTTON_MAX 21
#undef SDL_CONTROLLER_AXIS_LEFTX
#define SDL_CONTROLLER_AXIS_LEFTX SDL_GAMEPAD_AXIS_LEFTX
#undef SDL_CONTROLLER_AXIS_LEFTY
#define SDL_CONTROLLER_AXIS_LEFTY SDL_GAMEPAD_AXIS_LEFTY
#undef SDL_CONTROLLER_AXIS_RIGHTX
#define SDL_CONTROLLER_AXIS_RIGHTX SDL_GAMEPAD_AXIS_RIGHTX
#undef SDL_CONTROLLER_AXIS_RIGHTY
#define SDL_CONTROLLER_AXIS_RIGHTY SDL_GAMEPAD_AXIS_RIGHTY
#undef SDL_CONTROLLER_AXIS_TRIGGERLEFT
#define SDL_CONTROLLER_AXIS_TRIGGERLEFT SDL_GAMEPAD_AXIS_LEFT_TRIGGER
#undef SDL_CONTROLLER_AXIS_TRIGGERRIGHT
#define SDL_CONTROLLER_AXIS_TRIGGERRIGHT SDL_GAMEPAD_AXIS_RIGHT_TRIGGER
#undef SDL_CONTROLLER_AXIS_MAX
#define SDL_CONTROLLER_AXIS_MAX SDL_GAMEPAD_AXIS_COUNT

/* events (the window events are ported at their call sites: SDL3 has no SDL_WINDOWEVENT) */
#undef SDL_QUIT
#define SDL_QUIT SDL_EVENT_QUIT
#undef SDL_KEYDOWN
#define SDL_KEYDOWN SDL_EVENT_KEY_DOWN
#undef SDL_KEYUP
#define SDL_KEYUP SDL_EVENT_KEY_UP
#undef SDL_MOUSEMOTION
#define SDL_MOUSEMOTION SDL_EVENT_MOUSE_MOTION
#undef SDL_MOUSEBUTTONDOWN
#define SDL_MOUSEBUTTONDOWN SDL_EVENT_MOUSE_BUTTON_DOWN
#undef SDL_MOUSEBUTTONUP
#define SDL_MOUSEBUTTONUP SDL_EVENT_MOUSE_BUTTON_UP
#undef SDL_MOUSEWHEEL
#define SDL_MOUSEWHEEL SDL_EVENT_MOUSE_WHEEL
#undef SDL_FINGERDOWN
#define SDL_FINGERDOWN SDL_EVENT_FINGER_DOWN
#undef SDL_FINGERUP
#define SDL_FINGERUP SDL_EVENT_FINGER_UP
#undef SDL_FINGERMOTION
#define SDL_FINGERMOTION SDL_EVENT_FINGER_MOTION
#undef SDL_CONTROLLERDEVICEADDED
#define SDL_CONTROLLERDEVICEADDED SDL_EVENT_GAMEPAD_ADDED
#undef SDL_CONTROLLERDEVICEREMOVED
#define SDL_CONTROLLERDEVICEREMOVED SDL_EVENT_GAMEPAD_REMOVED
#undef SDL_CONTROLLERBUTTONDOWN
#define SDL_CONTROLLERBUTTONDOWN SDL_EVENT_GAMEPAD_BUTTON_DOWN
#undef SDL_CONTROLLERBUTTONUP
#define SDL_CONTROLLERBUTTONUP SDL_EVENT_GAMEPAD_BUTTON_UP
#undef SDL_CONTROLLERAXISMOTION
#define SDL_CONTROLLERAXISMOTION SDL_EVENT_GAMEPAD_AXIS_MOTION
#undef SDL_APP_WILLENTERBACKGROUND
#define SDL_APP_WILLENTERBACKGROUND SDL_EVENT_WILL_ENTER_BACKGROUND
#undef SDL_RENDER_TARGETS_RESET
#define SDL_RENDER_TARGETS_RESET SDL_EVENT_RENDER_TARGETS_RESET
#undef SDL_RENDER_DEVICE_RESET
#define SDL_RENDER_DEVICE_RESET SDL_EVENT_RENDER_DEVICE_RESET
#undef SDL_POLLSENTINEL
#define SDL_POLLSENTINEL SDL_EVENT_POLL_SENTINEL
#undef SDL_FIRSTEVENT
#define SDL_FIRSTEVENT SDL_EVENT_FIRST
#undef SDL_LASTEVENT
#define SDL_LASTEVENT SDL_EVENT_LAST

/* keys: SDL3 names the letter keys in capitals; the modifier masks gained SDL_ */
#undef KMOD_SHIFT
#define KMOD_SHIFT SDL_KMOD_SHIFT
#undef KMOD_CTRL
#define KMOD_CTRL SDL_KMOD_CTRL
#undef KMOD_ALT
#define KMOD_ALT SDL_KMOD_ALT
#undef KMOD_GUI
#define KMOD_GUI SDL_KMOD_GUI
#undef KMOD_NONE
#define KMOD_NONE SDL_KMOD_NONE
#undef SDL_NUM_SCANCODES
#define SDL_NUM_SCANCODES SDL_SCANCODE_COUNT

/* windows: SDL2's "desktop" fullscreen is SDL3's fullscreen without a set mode (sdlc_set_fullscreen) */
#define SDLC_FULLSCREEN_EXCLUSIVE 0x40000000u
#define SDLC_WINDOW_FULLSCREEN_EXCLUSIVE (SDL_WINDOW_FULLSCREEN | SDLC_FULLSCREEN_EXCLUSIVE)   /* (SDL2: SDL_WINDOW_FULLSCREEN) */
#undef SDL_WINDOW_FULLSCREEN_DESKTOP
#define SDL_WINDOW_FULLSCREEN_DESKTOP SDL_WINDOW_FULLSCREEN
#undef SDL_WINDOW_SHOWN
#define SDL_WINDOW_SHOWN 0
#undef SDL_WINDOW_ALLOW_HIGHDPI
#define SDL_WINDOW_ALLOW_HIGHDPI SDL_WINDOW_HIGH_PIXEL_DENSITY

/* renderer info (SDL3 has no SDL_RendererInfo: sdlc fills SDL2's fields it can) */
#define SDL_RENDERER_SOFTWARE 0x1u
#define SDL_RENDERER_ACCELERATED 0x2u
#define SDL_RENDERER_PRESENTVSYNC 0x4u
#define SDL_RENDERER_TARGETTEXTURE 0x8u
typedef struct SDL_RendererInfo {
    const char *name;
    Uint32 flags;
    int max_texture_width, max_texture_height;
} SDL_RendererInfo;

/* SDL2's scaling hint: SDL3 sets the scale mode per texture; textures created through
 * SDL_CreateTexture below take the mode last given here (SDL2's default: nearest). */
#undef SDL_HINT_RENDER_SCALE_QUALITY
#define SDL_HINT_RENDER_SCALE_QUALITY "SDLC_RENDER_SCALE_QUALITY"
static SDL_ScaleMode sdlc_default_scale = SDL_SCALEMODE_NEAREST;

/* ---- init ----------------------------------------------------------------------------------------- */
/* SDL2: 0 on success. One subsystem at a time: the combined call failed with an empty error in the
 * family's first SDL3 port (SDL3_UPGRADE.md, ajax-recomp) while separate calls worked. */
#undef SDL_Init
static inline int SDLC_Init(SDL_InitFlags flags)
{
    static const SDL_InitFlags each[] = {SDL_INIT_EVENTS, SDL_INIT_VIDEO, SDL_INIT_AUDIO, SDL_INIT_GAMEPAD, SDL_INIT_JOYSTICK};
    for (size_t i = 0; i < sizeof each / sizeof each[0]; i++)
        if ((flags & each[i]) && !SDL_InitSubSystem(each[i])) return -1;
    return 0;
}
#define SDL_Init SDLC_Init

/* ---- threads, time, files ------------------------------------------------------------------------ */
#undef SDL_CreateCond
#define SDL_CreateCond SDL_CreateCondition
#undef SDL_DestroyCond
#define SDL_DestroyCond SDL_DestroyCondition
#undef SDL_CondWait
#define SDL_CondWait SDL_WaitCondition
#undef SDL_CondSignal
#define SDL_CondSignal SDL_SignalCondition
#undef SDL_CondBroadcast
#define SDL_CondBroadcast SDL_BroadcastCondition
#undef SDL_atomic_t
#define SDL_atomic_t SDL_AtomicInt
#undef SDL_AtomicSet
#define SDL_AtomicSet SDL_SetAtomicInt
#undef SDL_AtomicGet
#define SDL_AtomicGet SDL_GetAtomicInt
#undef SDL_GetCPUCount
#define SDL_GetCPUCount SDL_GetNumLogicalCPUCores
#undef SDL_GetTicks64
#define SDL_GetTicks64 SDL_GetTicks
#undef SDL_SetThreadPriority
static inline int SDL_SetThreadPriority(SDL_ThreadPriority p) { return SDL_SetCurrentThreadPriority(p) ? 0 : -1; }
#undef SDL_RWFromFile
#define SDL_RWFromFile SDL_IOFromFile
#undef SDL_RWsize
#define SDL_RWsize SDL_GetIOSize
#undef SDL_RWclose
static inline int SDL_RWclose(SDL_IOStream *f) { return SDL_CloseIO(f) ? 0 : -1; }
#undef SDL_RWread
static inline size_t SDL_RWread(SDL_IOStream *f, void *p, size_t size, size_t n)
{ return size ? SDL_ReadIO(f, p, size * n) / size : 0; }

/* SDL3's base path belongs to SDL: copy it so the runner's SDL_free(base) stays right */
static inline char *sdlc_base_path(void)
{
    const char *b = SDL_GetBasePath();
    return b ? SDL_strdup(b) : NULL;
}
#undef SDL_GetBasePath
#define SDL_GetBasePath sdlc_base_path

#undef SDL_SetHint
static inline SDL_bool SDLC_SetHint(const char *name, const char *value)
{
    if (name && !strcmp(name, "SDLC_RENDER_SCALE_QUALITY")) {
        sdlc_default_scale = (value && (value[0] == '1' || value[0] == '2' || !SDL_strcasecmp(value, "linear")))
                                 ? SDL_SCALEMODE_LINEAR : SDL_SCALEMODE_NEAREST;
        return true;
    }
    return SDL_SetHintWithPriority(name, value, SDL_HINT_NORMAL);
}
#define SDL_SetHint SDLC_SetHint

/* ---- gamepads: SDL2's device indices over SDL3's joystick list ---------------------------------- */
/* SDL3 names joysticks by instance id only. Index n here is the n-th joystick of SDL_GetJoysticks. */
static inline SDL_JoystickID sdlc_joystick_at(int index)
{
    int n = 0;
    SDL_JoystickID id = 0, *ids = SDL_GetJoysticks(&n);
    if (ids && index >= 0 && index < n) id = ids[index];
    SDL_free(ids);
    return id;
}
static inline int sdlc_index_of(SDL_JoystickID id)
{
    int n = 0, at = -1;
    SDL_JoystickID *ids = SDL_GetJoysticks(&n);
    for (int i = 0; ids && i < n; i++) if (ids[i] == id) { at = i; break; }
    SDL_free(ids);
    return at;
}
#undef SDL_NumJoysticks
static inline int SDL_NumJoysticks(void) { int n = 0; SDL_JoystickID *ids = SDL_GetJoysticks(&n); SDL_free(ids); return n; }
#undef SDL_IsGameController
static inline SDL_bool SDL_IsGameController(int index) { SDL_JoystickID id = sdlc_joystick_at(index); return id && SDL_IsGamepad(id); }
/* (SDL3's ids start at 1; 0 is no joystick, which the runner tests as below zero) */
#undef SDL_JoystickGetDeviceInstanceID
static inline SDL_JoystickID SDL_JoystickGetDeviceInstanceID(int index)
{ SDL_JoystickID id = sdlc_joystick_at(index); return id ? id : (SDL_JoystickID)-1; }
#undef SDL_GameControllerOpen
static inline SDL_Gamepad *SDL_GameControllerOpen(int index) { SDL_JoystickID id = sdlc_joystick_at(index); return id ? SDL_OpenGamepad(id) : NULL; }
#undef SDL_JoystickGetDeviceGUID
static inline SDL_GUID SDL_JoystickGetDeviceGUID(int index) { return SDL_GetJoystickGUIDForID(sdlc_joystick_at(index)); }
#undef SDL_JoystickGetGUIDString
static inline void SDL_JoystickGetGUIDString(SDL_GUID guid, char *text, int size) { SDL_GUIDToString(guid, text, size); }
#undef SDL_GameControllerGetJoystick
#define SDL_GameControllerGetJoystick SDL_GetGamepadJoystick
#undef SDL_JoystickInstanceID
#define SDL_JoystickInstanceID SDL_GetJoystickID
#undef SDL_GameControllerClose
#define SDL_GameControllerClose SDL_CloseGamepad
#undef SDL_GameControllerName
#define SDL_GameControllerName SDL_GetGamepadName
#undef SDL_GameControllerGetButton
static inline Uint8 SDL_GameControllerGetButton(SDL_Gamepad *g, SDL_GamepadButton b) { return SDL_GetGamepadButton(g, b) ? 1 : 0; }
#undef SDL_GameControllerGetAxis
#define SDL_GameControllerGetAxis SDL_GetGamepadAxis
#undef SDL_GameControllerGetAttached
#define SDL_GameControllerGetAttached SDL_GamepadConnected

/* ---- keyboard, mouse ----------------------------------------------------------------------------- */
#undef SDL_ShowCursor
static inline int SDLC_ShowCursor(int toggle)
{
    if (toggle == 1) SDL_ShowCursor();
    else if (toggle == 0) SDL_HideCursor();
    return SDL_CursorVisible() ? 1 : 0;
}
#define SDL_ShowCursor SDLC_ShowCursor

/* ---- windows, displays ---------------------------------------------------------------------------- */
#undef SDL_CreateWindow
static inline SDL_Window *SDLC_CreateWindow(const char *title, int x, int y, int w, int h, Uint32 flags)
{
    (void)x; (void)y;   /* (SDL3 centres a new window; the runner only ever asked for centred) */
    SDL_Window *win = SDL_CreateWindow(title, w, h, (SDL_WindowFlags)(flags & ~(Uint32)SDLC_FULLSCREEN_EXCLUSIVE));
    if (win && (flags & SDLC_FULLSCREEN_EXCLUSIVE)) {   /* (exclusive: the display's own mode, as SDL2 took it) */
        const SDL_DisplayMode *m = SDL_GetDesktopDisplayMode(SDL_GetDisplayForWindow(win));
        if (m) SDL_SetWindowFullscreenMode(win, m);
    }
    return win;
}
#define SDL_CreateWindow SDLC_CreateWindow
/* SDL2: SDL_WINDOW_FULLSCREEN (exclusive: the desktop's mode) or SDL_WINDOW_FULLSCREEN_DESKTOP
 * (borderless) or 0. SDL3: one fullscreen flag and a mode, NULL for borderless. The runner's exclusive
 * request comes through sdlc_set_fullscreen(window, 2). */
static inline int sdlc_set_fullscreen(SDL_Window *w, int how)
{
    if (how == 2) {
        const SDL_DisplayMode *m = SDL_GetDesktopDisplayMode(SDL_GetDisplayForWindow(w));
        SDL_SetWindowFullscreenMode(w, m);
    } else {
        SDL_SetWindowFullscreenMode(w, NULL);
    }
    return SDL_SetWindowFullscreen(w, how != 0) ? 0 : -1;
}
#undef SDL_SetWindowFullscreen
static inline int SDLC_SetWindowFullscreen(SDL_Window *w, Uint32 flags)
{ return sdlc_set_fullscreen(w, (flags & SDLC_FULLSCREEN_EXCLUSIVE) ? 2 : (flags & SDL_WINDOW_FULLSCREEN) ? 1 : 0); }
#define SDL_SetWindowFullscreen SDLC_SetWindowFullscreen
typedef struct SDLC_DisplayMode { Uint32 format; int w, h, refresh_rate; void *driverdata; } SDLC_DisplayMode;
#undef SDL_GetWindowDisplayIndex
static inline int SDL_GetWindowDisplayIndex(SDL_Window *w) { SDL_DisplayID d = SDL_GetDisplayForWindow(w); return d ? (int)d : -1; }
#undef SDL_GetCurrentDisplayMode
static inline int SDLC_GetCurrentDisplayMode(int display, SDLC_DisplayMode *out)
{
    const SDL_DisplayMode *m = SDL_GetCurrentDisplayMode((SDL_DisplayID)display);
    if (!m || !out) return -1;
    out->format = m->format; out->w = m->w; out->h = m->h;
    out->refresh_rate = (int)(m->refresh_rate + 0.5f); out->driverdata = NULL;
    return 0;
}
#define SDL_GetCurrentDisplayMode SDLC_GetCurrentDisplayMode
/* SDL3's keyboard state is an array of bool (one byte each, as SDL2's Uint8 were) */
static inline const Uint8 *SDLC_GetKeyboardState(int *n) { return (const Uint8 *)SDL_GetKeyboardState(n); }
#define SDL_GetKeyboardState SDLC_GetKeyboardState
#undef SDL_DisplayMode
#define SDL_DisplayMode SDLC_DisplayMode   /* (after the wrappers above, which read SDL3's own) */
#undef SDL_GetWindowSize
static inline void SDLC_GetWindowSize(SDL_Window *w, int *x, int *y) { (void)SDL_GetWindowSize(w, x, y); }
#define SDL_GetWindowSize SDLC_GetWindowSize
#undef SDL_SetWindowSize
static inline void SDLC_SetWindowSize(SDL_Window *w, int x, int y) { (void)SDL_SetWindowSize(w, x, y); }
#define SDL_SetWindowSize SDLC_SetWindowSize
#undef SDL_GetWindowMinimumSize
static inline void SDLC_GetWindowMinimumSize(SDL_Window *w, int *x, int *y) { (void)SDL_GetWindowMinimumSize(w, x, y); }
#define SDL_GetWindowMinimumSize SDLC_GetWindowMinimumSize
#undef SDL_SetWindowMinimumSize
static inline void SDLC_SetWindowMinimumSize(SDL_Window *w, int x, int y) { (void)SDL_SetWindowMinimumSize(w, x, y); }
#define SDL_SetWindowMinimumSize SDLC_SetWindowMinimumSize
#undef SDL_HideWindow
static inline void SDLC_HideWindow(SDL_Window *w) { (void)SDL_HideWindow(w); }
#define SDL_HideWindow SDLC_HideWindow

/* ---- the renderer --------------------------------------------------------------------------------- */
/* SDL2's integer scaling was a flag beside the logical size; SDL3 has one logical presentation mode */
static SDL_bool sdlc_integer_scale = false;
#undef SDL_RenderSetLogicalSize
static inline int SDL_RenderSetLogicalSize(SDL_Renderer *r, int w, int h)
{
    SDL_RendererLogicalPresentation mode = (w <= 0 || h <= 0) ? SDL_LOGICAL_PRESENTATION_DISABLED
                                           : sdlc_integer_scale ? SDL_LOGICAL_PRESENTATION_INTEGER_SCALE
                                                                : SDL_LOGICAL_PRESENTATION_LETTERBOX;
    return SDL_SetRenderLogicalPresentation(r, w > 0 ? w : 0, h > 0 ? h : 0, mode) ? 0 : -1;
}
#undef SDL_RenderGetLogicalSize
static inline void SDL_RenderGetLogicalSize(SDL_Renderer *r, int *w, int *h)
{
    int lw = 0, lh = 0;
    SDL_RendererLogicalPresentation mode = SDL_LOGICAL_PRESENTATION_DISABLED;
    SDL_GetRenderLogicalPresentation(r, &lw, &lh, &mode);
    if (mode == SDL_LOGICAL_PRESENTATION_DISABLED) lw = lh = 0;
    if (w) *w = lw;
    if (h) *h = lh;
}
#undef SDL_RenderSetIntegerScale
static inline int SDL_RenderSetIntegerScale(SDL_Renderer *r, SDL_bool on)
{
    int w = 0, h = 0;
    sdlc_integer_scale = on;
    SDL_RenderGetLogicalSize(r, &w, &h);
    if (w > 0 && h > 0) SDL_RenderSetLogicalSize(r, w, h);
    return 0;
}
#undef SDL_RenderGetIntegerScale
static inline SDL_bool SDL_RenderGetIntegerScale(SDL_Renderer *r) { (void)r; return sdlc_integer_scale; }
#undef SDL_GetRendererOutputSize
static inline int SDL_GetRendererOutputSize(SDL_Renderer *r, int *w, int *h) { return SDL_GetCurrentRenderOutputSize(r, w, h) ? 0 : -1; }
#undef SDL_RenderGetViewport
static inline void SDL_RenderGetViewport(SDL_Renderer *r, SDL_Rect *rect) { (void)SDL_GetRenderViewport(r, rect); }
#undef SDL_RenderGetWindow
#define SDL_RenderGetWindow SDL_GetRenderWindow
#undef SDL_RenderSetVSync
static inline int SDL_RenderSetVSync(SDL_Renderer *r, int vsync) { return SDL_SetRenderVSync(r, vsync) ? 0 : -1; }
#undef SDL_RenderFlush
static inline int SDL_RenderFlush(SDL_Renderer *r) { return SDL_FlushRenderer(r) ? 0 : -1; }
#undef SDL_RenderClear
static inline int SDLC_RenderClear(SDL_Renderer *r) { return SDL_RenderClear(r) ? 0 : -1; }
#define SDL_RenderClear SDLC_RenderClear
#undef SDL_RenderPresent
static inline void SDLC_RenderPresent(SDL_Renderer *r) { (void)SDL_RenderPresent(r); }
#define SDL_RenderPresent SDLC_RenderPresent
#undef SDL_SetRenderDrawColor
static inline int SDLC_SetRenderDrawColor(SDL_Renderer *r, Uint8 cr, Uint8 cg, Uint8 cb, Uint8 ca)
{ return SDL_SetRenderDrawColor(r, cr, cg, cb, ca) ? 0 : -1; }
#define SDL_SetRenderDrawColor SDLC_SetRenderDrawColor
#undef SDL_SetRenderDrawBlendMode
static inline int SDLC_SetRenderDrawBlendMode(SDL_Renderer *r, SDL_BlendMode m) { return SDL_SetRenderDrawBlendMode(r, m) ? 0 : -1; }
#define SDL_SetRenderDrawBlendMode SDLC_SetRenderDrawBlendMode
#undef SDL_SetRenderTarget
static inline int SDLC_SetRenderTarget(SDL_Renderer *r, SDL_Texture *t) { return SDL_SetRenderTarget(r, t) ? 0 : -1; }
#define SDL_SetRenderTarget SDLC_SetRenderTarget
static inline SDL_FRect sdlc_frect(const SDL_Rect *r)
{ SDL_FRect f = {(float)r->x, (float)r->y, (float)r->w, (float)r->h}; return f; }
#undef SDL_RenderCopy
static inline int SDL_RenderCopy(SDL_Renderer *r, SDL_Texture *t, const SDL_Rect *src, const SDL_Rect *dst)
{
    SDL_FRect fs, fd;
    if (src) fs = sdlc_frect(src);
    if (dst) fd = sdlc_frect(dst);
    return SDL_RenderTexture(r, t, src ? &fs : NULL, dst ? &fd : NULL) ? 0 : -1;
}
#undef SDL_RenderFillRect
static inline int SDLC_RenderFillRect(SDL_Renderer *r, const SDL_Rect *rect)
{
    SDL_FRect f;
    if (rect) f = sdlc_frect(rect);
    return SDL_RenderFillRect(r, rect ? &f : NULL) ? 0 : -1;
}
#define SDL_RenderFillRect SDLC_RenderFillRect
#undef SDL_RenderReadPixels
static inline int SDLC_RenderReadPixels(SDL_Renderer *r, const SDL_Rect *rect, Uint32 format, void *pixels, int pitch)
{
    SDL_Surface *s = SDL_RenderReadPixels(r, rect);
    if (!s) return -1;
    int ok = SDL_ConvertPixels(s->w, s->h, s->format, s->pixels, s->pitch, (SDL_PixelFormat)format, pixels, pitch);
    SDL_DestroySurface(s);
    return ok ? 0 : -1;
}
#define SDL_RenderReadPixels SDLC_RenderReadPixels
#undef SDL_GetRendererInfo
static inline int SDL_GetRendererInfo(SDL_Renderer *r, SDL_RendererInfo *info)
{
    if (!r || !info) return -1;
    memset(info, 0, sizeof *info);
    info->name = SDL_GetRendererName(r);
    int vsync = 0;
    if (SDL_GetRenderVSync(r, &vsync) && vsync) info->flags |= SDL_RENDERER_PRESENTVSYNC;
    info->flags |= SDL_RENDERER_TARGETTEXTURE;
    info->flags |= (info->name && !strcmp(info->name, SDL_SOFTWARE_RENDERER)) ? SDL_RENDERER_SOFTWARE : SDL_RENDERER_ACCELERATED;
    info->max_texture_width = info->max_texture_height =
        (int)SDL_GetNumberProperty(SDL_GetRendererProperties(r), SDL_PROP_RENDERER_MAX_TEXTURE_SIZE_NUMBER, 0);
    return 0;
}

/* textures */
#undef SDL_CreateTexture
static inline SDL_Texture *SDLC_CreateTexture(SDL_Renderer *r, Uint32 format, int access, int w, int h)
{
    SDL_Texture *t = SDL_CreateTexture(r, (SDL_PixelFormat)format, (SDL_TextureAccess)access, w, h);
    if (t) SDL_SetTextureScaleMode(t, sdlc_default_scale);
    return t;
}
#define SDL_CreateTexture SDLC_CreateTexture
#undef SDL_UpdateTexture
static inline int SDLC_UpdateTexture(SDL_Texture *t, const SDL_Rect *rect, const void *pixels, int pitch)
{ return SDL_UpdateTexture(t, rect, pixels, pitch) ? 0 : -1; }
#define SDL_UpdateTexture SDLC_UpdateTexture
#undef SDL_SetTextureBlendMode
static inline int SDLC_SetTextureBlendMode(SDL_Texture *t, SDL_BlendMode m) { return SDL_SetTextureBlendMode(t, m) ? 0 : -1; }
#define SDL_SetTextureBlendMode SDLC_SetTextureBlendMode
#undef SDL_SetTextureScaleMode
static inline int SDLC_SetTextureScaleMode(SDL_Texture *t, SDL_ScaleMode m) { return SDL_SetTextureScaleMode(t, m) ? 0 : -1; }
#define SDL_SetTextureScaleMode SDLC_SetTextureScaleMode
#undef SDL_GetTextureScaleMode
static inline int SDLC_GetTextureScaleMode(SDL_Texture *t, SDL_ScaleMode *m) { return SDL_GetTextureScaleMode(t, m) ? 0 : -1; }
#define SDL_GetTextureScaleMode SDLC_GetTextureScaleMode
#undef SDL_QueryTexture
static inline int SDL_QueryTexture(SDL_Texture *t, Uint32 *format, int *access, int *w, int *h)
{
    if (!t) return -1;
    if (format) *format = (Uint32)t->format;
    if (access) *access = (int)SDL_GetNumberProperty(SDL_GetTextureProperties(t), SDL_PROP_TEXTURE_ACCESS_NUMBER, 0);
    if (w) *w = t->w;
    if (h) *h = t->h;
    return 0;
}

#ifdef __cplusplus
}
#endif

/* ---- Events: SDL2 gave mouse coordinates in the renderer's logical units whenever a logical size was set; SDL3
 * leaves that to SDL_ConvertEventToRenderCoordinates. The runner names its renderer (sdlc_event_renderer, set in
 * main.c, the only file that reads events) and the wrappers convert as SDL2 did: only under a logical size. */
static SDL_Renderer *sdlc_event_renderer;
static inline void sdlc_event_coords(SDL_Event *e)
{
    if (!e || !sdlc_event_renderer) return;
    int w = 0, h = 0;
    SDL_RendererLogicalPresentation mode = SDL_LOGICAL_PRESENTATION_DISABLED;
    if (SDL_GetRenderLogicalPresentation(sdlc_event_renderer, &w, &h, &mode) &&
        mode != SDL_LOGICAL_PRESENTATION_DISABLED && w > 0 && h > 0)
        SDL_ConvertEventToRenderCoordinates(sdlc_event_renderer, e);
}
static inline int SDLC_PollEvent(SDL_Event *e) { int r = SDL_PollEvent(e) ? 1 : 0; if (r) sdlc_event_coords(e); return r; }
static inline int SDLC_WaitEventTimeout(SDL_Event *e, int ms)
{ int r = SDL_WaitEventTimeout(e, ms) ? 1 : 0; if (r) sdlc_event_coords(e); return r; }
static inline int SDLC_PeepEvents(SDL_Event *e, int n, SDL_EventAction a, Uint32 lo, Uint32 hi)
{
    int r = SDL_PeepEvents(e, n, a, lo, hi);
    if (a != SDL_ADDEVENT) for (int i = 0; i < r; i++) sdlc_event_coords(&e[i]);
    return r;
}
#define SDL_PollEvent SDLC_PollEvent
#define SDL_WaitEventTimeout SDLC_WaitEventTimeout
#define SDL_PeepEvents SDLC_PeepEvents
#undef SDL_FIRSTEVENT
#define SDL_FIRSTEVENT SDL_EVENT_FIRST
#undef SDL_LASTEVENT
#define SDL_LASTEVENT SDL_EVENT_LAST
#undef SDL_POLLSENTINEL
#define SDL_POLLSENTINEL SDL_EVENT_POLL_SENTINEL

/* ---- the rest of SDL2's names the engine's tests use (threads, semaphores, virtual pads, setup) ---------------- */
#undef SDL_INIT_GAMECONTROLLER
#define SDL_INIT_GAMECONTROLLER SDL_INIT_GAMEPAD
#undef SDL_INIT_TIMER
#define SDL_INIT_TIMER 0u   /* (SDL3's timers need no subsystem) */
#undef SDL_SetMainReady
#define SDL_SetMainReady() ((void)0)   /* (SDL_MAIN_HANDLED: no SDL_main in SDL3's model either) */
#undef SDL_setenv
#define SDL_setenv SDL_setenv_unsafe
#undef SDL_USEREVENT
#define SDL_USEREVENT SDL_EVENT_USER
#undef SDL_threadID
#define SDL_threadID SDL_ThreadID
#define SDL_ThreadID() SDL_GetCurrentThreadID()   /* (a call; the type SDL_ThreadID is untouched) */
#undef SDL_AtomicCAS
#define SDL_AtomicCAS SDL_CompareAndSwapAtomicInt
#undef SDL_sem
#define SDL_sem SDL_Semaphore
#undef SDL_SemPost
static inline int SDLC_SemPost(SDL_Semaphore *s) { SDL_SignalSemaphore(s); return 0; }
#define SDL_SemPost SDLC_SemPost
#undef SDL_SemWait
static inline int SDLC_SemWait(SDL_Semaphore *s) { SDL_WaitSemaphore(s); return 0; }
#define SDL_SemWait SDLC_SemWait
#undef SDL_SemWaitTimeout
#ifndef SDL_MUTEX_TIMEDOUT
#define SDL_MUTEX_TIMEDOUT 1
#endif
static inline int SDLC_SemWaitTimeout(SDL_Semaphore *s, Uint32 ms) { return SDL_WaitSemaphoreTimeout(s, (Sint32)ms) ? 0 : SDL_MUTEX_TIMEDOUT; }
#define SDL_SemWaitTimeout SDLC_SemWaitTimeout
#undef SDL_JOYSTICK_TYPE_GAMECONTROLLER
#define SDL_JOYSTICK_TYPE_GAMECONTROLLER SDL_JOYSTICK_TYPE_GAMEPAD
#undef SDL_JoystickAttachVirtual
static inline int SDL_JoystickAttachVirtual(SDL_JoystickType type, int naxes, int nbuttons, int nhats)
{
    SDL_VirtualJoystickDesc d;
    SDL_INIT_INTERFACE(&d);
    d.type = (Uint16)type, d.naxes = (Uint16)naxes, d.nbuttons = (Uint16)nbuttons, d.nhats = (Uint16)nhats;
    const SDL_JoystickID id = SDL_AttachVirtualJoystick(&d);
    return id ? sdlc_index_of(id) : -1;   /* (SDL2 returned the new device's index) */
}
#undef SDL_JoystickDetachVirtual
static inline int SDL_JoystickDetachVirtual(int index) { return SDL_DetachVirtualJoystick(sdlc_joystick_at(index)) ? 0 : -1; }
#undef SDL_JoystickOpen
static inline SDL_Joystick *SDL_JoystickOpen(int index) { SDL_JoystickID id = sdlc_joystick_at(index); return id ? SDL_OpenJoystick(id) : NULL; }
#undef SDL_JoystickSetVirtualButton
static inline int SDL_JoystickSetVirtualButton(SDL_Joystick *j, int button, Uint8 value)
{ return SDL_SetJoystickVirtualButton(j, button, value != 0) ? 0 : -1; }
#undef SDL_JoystickSetVirtualAxis
static inline int SDL_JoystickSetVirtualAxis(SDL_Joystick *j, int axis, Sint16 value)
{ return SDL_SetJoystickVirtualAxis(j, axis, value) ? 0 : -1; }
#undef SDL_JoystickClose
#define SDL_JoystickClose SDL_CloseJoystick
#undef SDL_JoystickUpdate
#define SDL_JoystickUpdate SDL_UpdateJoysticks

#ifdef __ANDROID__   /* (renamed in SDL3) */
#define SDL_AndroidGetJNIEnv SDL_GetAndroidJNIEnv
#define SDL_AndroidGetActivity SDL_GetAndroidActivity
#endif

#endif
