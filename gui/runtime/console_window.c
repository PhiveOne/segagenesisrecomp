/* console_window.c - a port's console window, off unless settings.ini asks for it. GPL-3.0-or-later.
 *
 * NativeMD links ports as window programs, so none opens by itself. With  [console_window] show = 1  one is opened as the port
 * starts, before the runner begins to record what it prints, and the messages go there. Output that is redirected (PortBox's
 * log) stays where it goes. The runner writes settings.ini anew each time, so the setting is added to it again: the linker's
 * --wrap puts these functions around the runner's two. segagenesisrecomp is unchanged. */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <windows.h>

int __real_console_capture_install(void);
int __real_app_config_save(const char *path);

static int show;

static int redirected(DWORD which) {
    const HANDLE h = GetStdHandle(which);
    return h && h != INVALID_HANDLE_VALUE && GetFileType(h) != FILE_TYPE_UNKNOWN;
}
static void open_window(void) {
    const int out = redirected(STD_OUTPUT_HANDLE), err = redirected(STD_ERROR_HANDLE);
    if ((out && err) || !AllocConsole()) return;
    SetConsoleOutputCP(CP_UTF8);
    if (!out && freopen("CONOUT$", "w", stdout)) setvbuf(stdout, NULL, _IONBF, 0);
    if (!err && freopen("CONOUT$", "w", stderr)) setvbuf(stderr, NULL, _IONBF, 0);
}
/* The setting in the settings.ini beside the program. */
static int asked(void) {
    wchar_t path[1024];
    const DWORD n = GetModuleFileNameW(NULL, path, 1000);
    wchar_t *name = n && n < 1000 ? wcsrchr(path, L'\\') : NULL;
    if (!name) return 0;
    wcscpy(name + 1, L"settings.ini");
    FILE *f = _wfopen(path, L"r");
    if (!f) return 0;
    char line[512];
    int here = 0, on = 0, value;
    while (fgets(line, sizeof line, f)) {
        const char *s = line + strspn(line, " \t");
        if (*s == '[') here = !strncmp(s, "[console_window]", 16);
        else if (here && sscanf(s, "show = %d", &value) == 1) on = value != 0;
    }
    fclose(f);
    return on;
}

int __wrap_console_capture_install(void) {
    show = asked();
    if (show) open_window();
    return __real_console_capture_install();
}
int __wrap_app_config_save(const char *path) {
    const int ok = __real_app_config_save(path);
    FILE *f = ok ? fopen(path, "ab") : NULL;
    if (f) {
        fprintf(f, "\n[console_window]\n; 1 opens a text window with the port's messages beside the game, from the next start on; 0 none\nshow = %d\n", show);
        fclose(f);
    }
    return ok;
}
