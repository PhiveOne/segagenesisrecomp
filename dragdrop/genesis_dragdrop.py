"""Drag-and-drop Sega Genesis / Mega Drive cartridge recompiler.

recompile ROM   Read the cartridge header and 68000 vector table, write a
                generic game project (game.toml + GameSpec + CMake) under
                .local/ports/<name>/, statically recompile the ROM's 68000 code
                to C and build a native Windows executable with the shared runner.
play PORT_DIR   Launch a built port (used by the port's Play.bat).
sdl3-port PORT_DIR
                Local change: move a port written before the SDL3 runner to
                SDL3 (its CMakeLists.txt's SDL lines; UPDATE_RUNNERS.bat runs it).
restore PORT_DIR
                Local change: recompile a cleaned port (only the program, rom.bin
                and the player's files left in its folder) from its own rom.bin,
                keeping the player's files (UPDATE_RUNNERS.bat runs it).

Generic projects use the framework's documented minimal bring-up posture (as in
its Puyo Puyo / Rocket Knight bring-ups): discovery is the recompiler's
heuristic (vector-table seeds + call/branch walk + jump-table auto-walk), and
the Tier-3 interpreter floor is always on, so any routine discovery missed runs
correctly on the interpreter instead of failing. Nothing here invents
game-specific RAM addresses.

Everything this script writes stays under .local/ (private): generated C and
ROM copies contain the game's code.
"""
import argparse
import json
import os
import re
import shutil
import subprocess
import sys
import time
import unicodedata
import zlib
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
PORTS = REPO / ".local" / "ports"
MARKER = "genesis-dragdrop-port.json"
# Play.bat: run the port with its console output saved to b\Release\console.log
# (the previous run's log is kept as console.previous.log). The console window
# starts minimised, since its messages now go to the file.
PLAY_BAT = ("@echo off\r\n"
            "rem Console output is saved to b\\Release\\console.log;\r\n"
            "rem the previous run's log is kept as console.previous.log.\r\n"
            'cd /d "%~dp0b\\Release"\r\n'
            "if exist console.log move /y console.log console.previous.log >nul\r\n"
            'start "" /min cmd /c ".\\GenesisPort.exe rom.bin %* > console.log 2>&1"\r\n')
PREFIX = "game"                       # C identifier used for generated files
# GENESIS_BUILD_JOBS lets a batch run of several ports at once share the CPU (tools/build_ports.py sets it).
BUILD_JOBS = int(os.environ.get('GENESIS_BUILD_JOBS', '').strip() or 0) or max(2, min(os.cpu_count() or 2, 16))
GENERATOR = "Ninja"   # the framework builds Windows ports with MinGW GCC/G++ and Ninja
# Cartridges (by CRC32) built as the engine's interpreter-only LLE program
# (GENESIS_EXECUTION_PROFILE=lle). Their whole game runs in interrupt handlers
# that switch tasks, or they call their system through A-line or F-line
# exceptions; recompiled code's native call stack cannot follow either. See
# "interrupts in the interpreter-only build" and "A-line and F-line exceptions"
# in LOCAL_CHANGES.md.
INTERPRETED_GAMES = {
    0x25DFE62A: "Darius II (Japan): V-int task scheduler",
    0xF1E22F43: "Sagaia (USA), Darius II overseas: the same",
    0xF6B6A9D8: "Heavy Nova (USA): calls its system with F-line instructions",
    0x2B75B52F: "Star Cruiser (Japan): calls its system with A-line instructions",
    0xD757F924: "Twinkle Tale (Japan): F-line instructions",
    0xCE36E6CC: "Kid Chameleon (USA, Europe): task scheduler, a stack for each task",
    0xC24BC5E4: "Wonder Boy III - Monster Lair (Japan, Europe): the same",
    0x45A50F96: "Wonder Boy V - Monster World III (Japan, Korea): tasks that suspend themselves",
    0x202ABAA8: "DJ Boy (Japan): handlers resume tasks by rewriting the exception frame",
}
# Cartridges (by CRC32) whose own boot ROM runs before the game and leaves work
# RAM the game reads without setting. The port starts at the game's reset
# vector, so the generated GameSpec writes these bytes as its entry point runs
# (where the boot ROM would have run; GameSpec.on_post_reset is never called by
# this engine); each list holds only what survives the game's own RAM clear.
# Earth Defense is a Realtec cart: the console starts in the boot block at ROM
# $7E000 (its own vectors), which writes $0031/$0025/$008C at $E09000 (the
# $FF9000 mirror) and $FFF800-$FFF807, then programs the mapper ($402000 = 4,
# $404000 = 0, $400000 = 1: the whole 512 KB linear) and jumps to the game at
# $300. The game clears only $FF0000-$FF6BFF ($AC28), and its intro ($D4A0,
# $D88E) runs the START check only when $FF9000/$FF9002 hold $0031/$0025;
# without them the title froze on the ship picture and ignored START.
BOOT_RAM = {
    0x3519C422: ("Earth Defense (Realtec boot block at ROM $7E000)",
                 [(0xFF9000, bytes.fromhex("00310025008C")),
                  (0xFFF800, bytes.fromhex("0098040080010098"))]),
}


def mingw_root():
    """MinGW prefix holding the GCC runtime DLLs (bin/libgcc_s_seh-1.dll ...):
    $GENESIS_MINGW_ROOT, else .local/mingw-sdl2 in this checkout when it has them,
    else the compiler's own prefix (the engine's default).
    Local change (SDL3, 2026-12-24): SDL itself now comes from sdl3_root()."""
    env = os.environ.get("GENESIS_MINGW_ROOT")
    if env:
        return Path(env)
    local = REPO / ".local" / "mingw-sdl2"
    if (local / "bin" / "libgcc_s_seh-1.dll").is_file():
        return local
    return None


def sdl3_root():
    """Local change (SDL3, 2026-12-24; C:\\agent\\SDL3_UPGRADE.md): the MinGW SDL3 prefix
    (include/SDL3, lib/libSDL3.dll.a, lib/cmake/SDL3, bin/SDL3.dll):
    $GENESIS_SDL3_ROOT, else .local/sdl3 in this checkout."""
    env = os.environ.get("GENESIS_SDL3_ROOT")
    if env:
        return Path(env)
    local = REPO / ".local" / "sdl3"
    if (local / "lib" / "cmake" / "SDL3").is_dir():
        return local
    return None


EXTS = (".bin", ".md", ".gen", ".smd")
MAX_ROM = 4 * 1024 * 1024             # plain cartridge address space (no SSF2 mapper)


def say(text):
    # A header with bytes the console's code page cannot show (Golden Axe's
    # decodes to U+FFFD) must not stop the build: substitute them.
    line = f"[genesis-dragdrop] {text}"
    enc = getattr(sys.stdout, "encoding", None) or "utf-8"
    print(line.encode(enc, "replace").decode(enc), flush=True)


def run(cmd, **kw):
    say("> " + " ".join(str(c) for c in cmd))
    return subprocess.run([str(c) for c in cmd], **kw)


# ---------------------------------------------------------------- ROM reading
def deinterleave_smd(data):
    """.smd: 512-byte copier header, then 16 KiB blocks storing the odd bytes
    in the first half and the even bytes in the second half."""
    body = data[512:]
    if len(body) % 16384:
        raise SystemExit("SMD image is not a whole number of 16 KiB blocks.")
    out = bytearray(len(body))
    for b in range(0, len(body), 16384):
        block = body[b:b + 16384]
        out[b + 1:b + 16384:2] = block[:8192]
        out[b:b + 16384:2] = block[8192:]
    return bytes(out)


def load_rom(path):
    data = path.read_bytes()
    kind = "raw"
    if path.suffix.lower() == ".smd" or (len(data) % 16384 == 512 and data[0x100 + 512:0x104 + 512] != b"SEGA"):
        data = deinterleave_smd(data)
        kind = "smd (deinterleaved)"
    elif len(data) % 16384 == 512 and data[0x100 + 512:0x104 + 512] == b"SEGA":
        data = data[512:]
        kind = "512-byte header stripped"
    if data[0x100:0x104] != b"SEGA" and data[0x101:0x105] != b"SEGA":
        raise SystemExit("No 'SEGA' signature at $100: not a Genesis/Mega Drive cartridge image "
                         "(32X, Sega CD and Master System images are not supported).")
    if len(data) > MAX_ROM:
        raise SystemExit(f"ROM is {len(data)} bytes; images over 4 MiB need a bank mapper "
                         "(Super Street Fighter II) that this generic project does not declare.")
    return data, kind


def be32(data, offset):
    return int.from_bytes(data[offset:offset + 4], "big")


def header_text(field):
    """A header text field as printable ASCII.

    Many Japanese-made cartridges write their names in Shift-JIS: Columns
    (USA, Europe) has full-width "\uff23\uff2f\uff2c\uff35\uff2d\uff2e\uff33" at $150 and katakana at $120.
    Read a byte at a time, that kept only each character's second byte
    ("bnktlmr@@@@@@@@@" in the window title). A field that is valid Shift-JIS
    with no control characters is decoded and folded to ASCII (NFKC turns
    full-width letters and the ideographic space into plain ones); kana and
    kanji have no ASCII form and drop out, so a Japanese-only name comes back
    empty and the caller falls back to the file name. Anything else keeps only
    its printable ASCII bytes: some dumps (Golden Axe (World)) store binary in
    the name fields, and U+FFFD substitutes would print as console garbage and
    leak into the generated C and game.toml."""
    raw = None
    if any(c >= 0x80 for c in field):
        try:
            decoded = bytes(field).decode("cp932")
        except UnicodeDecodeError:
            decoded = None
        if decoded is not None and not any(unicodedata.category(ch) == "Cc" for ch in decoded):
            raw = "".join(ch for ch in unicodedata.normalize("NFKC", decoded) if " " <= ch <= "~")
    if raw is None:
        raw = "".join(chr(c) for c in field if 0x20 <= c <= 0x7E)
    return re.sub(r"\s+", " ", raw).strip()


def header(data, name=None):
    def text(a, b):
        return header_text(data[a:b])
    vectors = [be32(data, i * 4) for i in range(64)]
    sram = data[0x1B0:0x1B2] == b"RA"
    return {
        "title": (text(0x150, 0x180) or (name or "").strip()
                  or text(0x120, 0x150) or "Genesis game"),
        "serial": text(0x180, 0x18E),
        "region": text(0x1F0, 0x1F3),
        "ssp": vectors[0],
        "entry": vectors[1],
        "hblank": vectors[28],     # level-4 autovector (HInt)
        "vblank": vectors[30],     # level-6 autovector (VInt)
        "vectors": vectors,
        "sram": sram,
        "crc32": zlib.crc32(data),
        "size": len(data),
    }


def code_seeds(h, size):
    """Every distinct exception vector that points into ROM at an even address
    (the framework seeds the vector table the same way; the Puyo bring-up also
    lists the shared default handler)."""
    seeds = []
    for v in [h["entry"], h["vblank"], h["hblank"]] + h["vectors"][2:64]:
        v &= 0xFFFFFF
        if 0x200 <= v < size and not v & 1 and v not in seeds:
            seeds.append(v)
    return seeds


# ------------------------------------------------------------ project writing
def slugify(name):
    return re.sub(r"[^A-Za-z0-9]+", "-", name).strip("-")[:40] or "game"


# No-Intro / TOSEC region tags in the file name, e.g. "Game (Japan).bin".
JAPAN_TAGS = {"japan", "j", "jp", "jpn"}
OVERSEAS_TAGS = {"usa", "u", "us", "europe", "e", "eu", "world", "w", "brazil", "b",
                 "korea", "k", "australia", "a", "canada", "france", "germany", "spain",
                 "italy", "uk", "sweden", "netherlands"}
AMERICA_TAGS = {"usa", "u", "us", "world", "w", "brazil", "b", "canada", "america"}


def console_region(stem):
    """The console a dump was sold for, from its file name's region tag: "J"
    (Japanese), "U" (overseas), or None when the name has no tag or lists both
    markets. Japan with Europe or Korea but not America is "J": the overseas
    console is an American one, which Bare Knuckle II (Japan, Europe) refuses. The cartridge header's region field is sometimes wrong (Atomic
    Robo-Kid (Japan) says "U" and shows no story text on an overseas console)."""
    japan = overseas = america = False
    for group in re.findall(r"\(([^()]*)\)", stem):
        for word in re.split(r"\s*,\s*", group.strip().lower()):
            japan |= word in JAPAN_TAGS
            overseas |= word in OVERSEAS_TAGS
            america |= word in AMERICA_TAGS
    if japan and not america:
        return "J"
    if japan != overseas:
        return "J" if japan else "U"
    return None


def c_string(s):
    return '"' + s.replace("\\", "\\\\").replace('"', '\\"') + '"'


def write_project(port, rom_name, h):
    game = port / "game"
    seeds = code_seeds(h, h["size"])
    if (h["entry"] & 0xFFFFFF) not in seeds:
        raise SystemExit(f"The entry-point vector ${h['entry']:08X} does not point into the ROM; "
                         "this image cannot be handled generically.")
    # Interrupt hooks. A vector into the seeded ROM region or into work RAM is
    # called directly (a work-RAM jump the game writes at boot is dispatched at
    # run time). A vector anywhere else in the ROM - the header/vector-table
    # region below $200; Desert Strike's H-int points at an RTE stub at $80 -
    # is still called: the Tier-3 interpreter floor executes whatever the
    # cartridge's own vectors point at, as the console does. A vector outside
    # both the ROM and work RAM has no faithful target: the hook stays NULL
    # (game_spec.h NULL-checks every hook) and the runner skips that interrupt.
    hooks = {}
    for name, addr in (("V-int (IRQ6)", h["vblank"]), ("H-int (IRQ4)", h["hblank"])):
        a = addr & 0xFFFFFF
        if a not in seeds and not 0xFF0000 <= a <= 0xFFFFFE:
            if not a & 1 and a < h["size"]:
                say(f"  NOTE: the {name} vector ${addr:08X} points into the header/vector-table "
                    "region; the interpreter floor runs what is there, as the cartridge's own "
                    "vectors do.")
                hooks[name] = a
            else:
                say(f"  NOTE: the {name} vector ${addr:08X} points neither into the ROM nor into "
                    "work RAM; the port gets no hook for it and the runner skips that interrupt.")
                hooks[name] = None
        else:
            hooks[name] = a
    ssp = h["ssp"] & 0xFFFFFF
    if ssp == 0:
        # SSP $00000000 is legal: the first push wraps to $FFFFFC, so the stack
        # top is the end of work RAM (Thunder Force III/IV do this).
        ssp = 0x1000000
    elif not 0xFF0000 <= ssp <= 0x1000000:
        ssp = 0xFFFE00   # unusual SSP; fall back to the top of work RAM like most carts
    (game / "game.toml").write_text(f"""# Generic drag-and-drop configuration for {h['title']}.
# Derived only from the cartridge header and 68000 vector table.
# ROM CRC32 {h['crc32']:08X}, {h['size']} bytes, serial "{h['serial']}", region "{h['region']}".
# Vectors: SSP ${h['ssp']:08X}, entry ${h['entry']:06X}, V-int ${h['vblank']:06X}, H-int ${h['hblank']:06X}.
#
# Discovery is the recompiler's heuristic (vector-table seeds, call/branch walk,
# validator-gated jump-table auto-walk). Anything it misses runs on the Tier-3
# interpreter floor at play time and is listed in dispatch_misses.toml beside
# the executable. No game-specific RAM addresses are guessed: the cosmetic
# Sonic-shaped fields stay 0; only the stack fields (from the vector table)
# are load-bearing.
#
# initial_ssp is the top of work RAM, not the cartridge SSP: the runner clamps
# A7 down to initial_ssp on every call push, a workaround from its original
# games. A game that moves its stack above its initial SSP (Thunder Force II
# runs its game on a stack at $FFC000, SSP $FFB000) would be broken by it, and
# a 68000 has no such clamp. Interrupts still use the cartridge SSP.

[game]
output_prefix = "{PREFIX}"
jump_table_autodiscovery = true
{"thorough_discovery = true" if h.get("thorough") else ""}
[ram_layout]
game_mode      = 0x000000
vint_runcount  = 0x000000
vint_routine   = 0x000000
plc_pending    = 0x000000
initial_ssp    = 0x01000000
vbla_stack     = 0x{ssp:08X}
intr_stack     = 0x{ssp:08X}
player_object  = 0x000000
level_modes    = []

[functions]
extra = [{", ".join(f"0x{s:06X}" for s in seeds)}]
""", encoding="utf-8", newline="\n")

    region_line = ""
    if h.get("console"):
        region_line = (f"\n    /* From the ROM file's region tag; header region \"{h['region']}\". */"
                       f"\n    .console_region        = '{h['console']}',")
    boot_ram = BOOT_RAM.get(h["crc32"])
    boot_fn = boot_call = ""
    if boot_ram:
        writes = "".join(f"\n    g_ram[0x{(a + i) & 0xFFFF:04X}] = 0x{b:02X};"
                         for a, data in boot_ram[1] for i, b in enumerate(data))
        boot_fn = (f"/* Work RAM left by the cartridge's own boot ROM, which the port does not run:"
                   f"\n * {boot_ram[0]}. See BOOT_RAM in genesis_dragdrop.py. */"
                   f"\nstatic void game_boot_ram(void)\n{{{writes}\n}}\n\n")
        boot_call = "game_boot_ram(); "
    vint_fn = vint_field = ""
    if hooks["V-int (IRQ6)"] is not None:
        vint_fn = f"static void game_call_vblank(void) {{ recomp_call_addr(0x{hooks['V-int (IRQ6)']:06X}u); }}\n"
        vint_field = "\n    .call_vblank           = game_call_vblank,"
    hint_fn = hint_field = ""
    if hooks["H-int (IRQ4)"] is not None:
        hint_fn = f"static void game_call_hblank(void) {{ recomp_call_addr(0x{hooks['H-int (IRQ4)']:06X}u); }}\n"
        hint_field = "\n    .call_hblank           = game_call_hblank,"
    (game / f"{PREFIX}_spec.c").write_text(f"""/*
 * Generic GameSpec written by genesis_dragdrop.py for {h['title']}.
 * Minimal bring-up spec (entry + interrupt dispatchers + ROM identity), the
 * framework's documented posture for a game without a curated disassembly.
 *
 * An omitted interrupt hook stays NULL: the cartridge's vector for that
 * interrupt points outside the ROM and work RAM, so the port has no faithful
 * target for it; the runner NULL-checks every hook and skips that interrupt.
 */
#include "game_spec.h"
#include "genesis_runtime.h"

#include <stddef.h>
#include <stdint.h>

{boot_fn}static void game_call_entry_point(void) {{ {boot_call}recomp_call_addr(0x{h['entry'] & 0xFFFFFF:06X}u); }}
{vint_fn}{hint_fn}
const GameSpec g_game_spec = {{
    .display_name          = {c_string(h['title'])},
    .short_name            = "GENERIC",
    .expected_rom_crc32    = 0x{h['crc32']:08X}u,
    .expected_rom_size     = 0x{h['size']:X}u,
    .call_entry_point      = game_call_entry_point,{vint_field}{hint_field}{region_line}
}};
""", encoding="utf-8", newline="\n")

    engine = REPO.as_posix()
    (port / "CMakeLists.txt").write_text(f"""# Generic Genesis consumer written by genesis_dragdrop.py (layout follows the
# framework's published game repositories).
cmake_minimum_required(VERSION 3.19)
project(GenesisDragDropPort LANGUAGES C CXX)
set(CMAKE_C_STANDARD 11)
set(CMAKE_CXX_STANDARD 17)
# Ninja is single-config: keep the executable in b/Release (Play.bat, refine).
set(CMAKE_RUNTIME_OUTPUT_DIRECTORY "${{CMAKE_BINARY_DIR}}/Release")

set(RECOMP_ROOT "{engine}")
set(RUNNER_ROOT "${{RECOMP_ROOT}}/runner")
{SDL3_CMAKE}
include("${{RECOMP_ROOT}}/cmake/GenesisRecompGenerated.cmake")
genesisrecomp_runner_sources(RUNNER_SOURCES TRACE OFF REVERSE_DEBUG OFF)
genesisrecomp_add_generated_sources(GENERATED_SOURCES {PREFIX} "${{CMAKE_CURRENT_SOURCE_DIR}}/game" "{rom_name}"
    REVERSE_DEBUG OFF)

add_executable(GenesisPort ${{RUNNER_SOURCES}} ${{GENERATED_SOURCES}} game/{PREFIX}_spec.c)
genesisrecomp_runner_target(GenesisPort)
add_dependencies(GenesisPort ${{GENERATED_SOURCES_TARGET}})
target_compile_definitions(GenesisPort PRIVATE INCLUDE_GENERATED_CODE=1 ENABLE_RECOMPILED_CODE=1 OWN_BACKEND=1
    DEFAULT_DEBUG_PORT=4390)
target_include_directories(GenesisPort PRIVATE
    "${{RUNNER_ROOT}}" "${{RUNNER_ROOT}}/include" "${{RUNNER_ROOT}}/video"
    "${{RUNNER_ROOT}}/external/ymfm/src" "${{RUNNER_ROOT}}/external/superzazu"
    "${{RUNNER_ROOT}}/external/clowncommon" "${{RECOMP_ROOT}}/recompiler/src"
    "${{CMAKE_CURRENT_SOURCE_DIR}}/game")
{SDL3_LINK}
if(MSVC)
    target_compile_options(GenesisPort PRIVATE /W3 /WX- /utf-8 /wd4102 /wd4996 /wd4013)
    set_source_files_properties(${{GENERATED_SOURCES}} PROPERTIES COMPILE_FLAGS "/bigobj")
endif()
add_custom_command(TARGET GenesisPort POST_BUILD
    COMMAND ${{CMAKE_COMMAND}} -E copy_if_different "${{CMAKE_CURRENT_SOURCE_DIR}}/game/{rom_name}"
            "$<TARGET_FILE_DIR:GenesisPort>/{rom_name}")
""", encoding="utf-8", newline="\n")
    return seeds


# Local change (SDL3, 2026-12-24; C:\agent\SDL3_UPGRADE.md): the port CMake's SDL lines. A port written
# before the move has the SDL2 lines below; `sdl3-port PORT_DIR` (UPDATE_RUNNERS.bat runs it) swaps them.
SDL2_CMAKE = """# SDL2 from the MinGW prefix (GENESIS_MINGW_ROOT, passed by genesis_dragdrop.py;
# default: the compiler's own prefix).
if(NOT GENESIS_MINGW_ROOT)
    get_filename_component(_cc_dir "${CMAKE_C_COMPILER}" DIRECTORY)
    get_filename_component(GENESIS_MINGW_ROOT "${_cc_dir}/.." REALPATH)
endif()
set(SDL2_DIR "${GENESIS_MINGW_ROOT}/lib/cmake/SDL2" CACHE PATH "" FORCE)
find_package(SDL2 REQUIRED CONFIG NO_DEFAULT_PATH PATHS "${SDL2_DIR}")
"""
SDL2_LINK = "target_link_libraries(GenesisPort PRIVATE SDL2::SDL2main SDL2::SDL2 ws2_32 comdlg32)"
SDL3_CMAKE = """# The GCC runtime DLLs from the MinGW prefix (GENESIS_MINGW_ROOT, passed by
# genesis_dragdrop.py; default: the compiler's own prefix).
if(NOT GENESIS_MINGW_ROOT)
    get_filename_component(_cc_dir "${CMAKE_C_COMPILER}" DIRECTORY)
    get_filename_component(GENESIS_MINGW_ROOT "${_cc_dir}/.." REALPATH)
endif()
# SDL3 from GENESIS_SDL3_ROOT (default: the engine's .local/sdl3); the runner
# renders Vulkan first, Direct3D 12 next (runner/video/genesis_display.c).
if(NOT GENESIS_SDL3_ROOT)
    set(GENESIS_SDL3_ROOT "${RECOMP_ROOT}/.local/sdl3")
endif()
set(GENESIS_SDL3_ROOT "${GENESIS_SDL3_ROOT}" CACHE PATH "MinGW SDL3 prefix" FORCE)
set(SDL3_DIR "${GENESIS_SDL3_ROOT}/lib/cmake/SDL3" CACHE PATH "" FORCE)
find_package(SDL3 REQUIRED CONFIG NO_DEFAULT_PATH PATHS "${SDL3_DIR}")
"""
SDL3_LINK = "target_link_libraries(GenesisPort PRIVATE SDL3::SDL3 ws2_32 comdlg32)   # (SDL3: no SDLmain)"


def sdl3_port(port_dir):
    """Local change (SDL3): move a port written before the SDL3 runner to SDL3. Only the port's own
    CMakeLists.txt changes (its SDL lines); the build tree reconfigures itself on the next build. The
    SDL2 version is kept beside it as CMakeLists.sdl2.txt. Returns 0 when done or nothing to do."""
    port = Path(port_dir).resolve()
    cml = port / "CMakeLists.txt"
    if not (port / MARKER).exists() or not cml.is_file():
        say(f"{port.name}: not a drag-and-drop port; left alone")
        return 0
    text = cml.read_text(encoding="utf-8")
    if "find_package(SDL3" in text:
        return 0
    if SDL2_CMAKE not in text or SDL2_LINK not in text:
        say(f"{port.name}: CMakeLists.txt has no SDL2 lines this tool wrote; drop the ROM again to rebuild it")
        return 1
    backup = port / "CMakeLists.sdl2.txt"
    if not backup.exists():
        backup.write_text(text, encoding="utf-8", newline="\n")
    cml.write_text(text.replace(SDL2_CMAKE, SDL3_CMAKE).replace(SDL2_LINK, SDL3_LINK),
                   encoding="utf-8", newline="\n")
    say(f"{port.name}: CMakeLists.txt moved to SDL3 (the SDL2 one kept as CMakeLists.sdl2.txt)")
    return 0


# ------------------------------------------------------------------ recompile
def recompile(rom, refine_pass=True, thorough=False):
    rom = Path(rom).resolve()
    if not rom.is_file():
        raise SystemExit(f"Not a file: {rom}")
    if rom.suffix.lower() not in EXTS:
        raise SystemExit(f"Expected a Genesis cartridge ({', '.join(EXTS)}), got: {rom.name}")
    if not shutil.which("cmake"):
        raise SystemExit("CMake was not found on PATH.")
    for tool in ("gcc", "g++", "ninja"):
        if not shutil.which(tool):
            raise SystemExit(f"{tool} was not found on PATH (the engine builds Windows ports with MinGW and Ninja).")
    data, kind = load_rom(rom)
    h = header(data, name=rom.stem)
    h["console"] = console_region(rom.stem)
    h["thorough"] = thorough
    slug = slugify(rom.stem)
    port = PORTS / slug
    say(f"ROM: {rom.name}  ({h['size']} bytes, {kind}, CRC32 {h['crc32']:08X})")
    say(f"Header: \"{h['title']}\"  serial \"{h['serial']}\"  region \"{h['region']}\"  "
        f"SRAM {'yes' if h['sram'] else 'no'}")
    if h["console"]:
        say(f"Console: {'Japanese' if h['console'] == 'J' else 'overseas'} (from the file name's region tag)")
    say(f"Vectors: entry ${h['entry'] & 0xFFFFFF:06X}  V-int ${h['vblank'] & 0xFFFFFF:06X}  "
        f"H-int ${h['hblank'] & 0xFFFFFF:06X}  SSP ${h['ssp']:08X}")

    if port.exists():
        if not (port / MARKER).exists():
            raise SystemExit(f"{port} exists but was not made by this tool; move it away first.")
        say(f"Replacing previous port at {port}")
        retired = port.with_name(port.name + ".old")
        shutil.rmtree(retired, ignore_errors=True)
        try:
            port.rename(retired)
        except OSError:
            raise SystemExit(f"Cannot replace {port}: it is in use. Close the game and any window inside it.")
        shutil.rmtree(retired, ignore_errors=True)
    make_port(port, rom, data, kind, h, refine_pass)


def make_port(port, rom, data, kind, h, refine_pass=True):
    """Write the project into `port`, which has no game/ or b/ yet, and build it. Returns the executable."""
    slug = port.name
    (port / "game").mkdir(parents=True)
    rom_name = "rom.bin"
    (port / "game" / rom_name).write_bytes(data)
    (port / MARKER).write_text(json.dumps({"source_rom": str(rom), "slug": slug}, indent=2), encoding="utf-8")
    started = time.time()

    say(f"Step 1/{3 if refine_pass else 2}: writing the generic game project (game.toml, GameSpec, CMake)...")
    seeds = write_project(port, rom_name, h)
    say(f"  seeded {len(seeds)} code entry points from the vector table")

    steps = 2 if refine_pass else 1
    say(f"Step 2/{steps + 1}: recompiling 68000 code to C and compiling ({BUILD_JOBS} jobs; "
        "usually under a minute)...")
    build = port / "b"
    log = port / "build.log"
    log.write_text("", encoding="utf-8")
    lle = INTERPRETED_GAMES.get(h["crc32"])
    if lle:
        say(f"  interpreter-only build: {lle}")
    cmake_build(port, build, log, configure=True, lle=bool(lle))
    exe = build / "Release" / "GenesisPort.exe"
    if not exe.exists():
        raise SystemExit(f"Build finished but {exe} is missing; see {log}")

    refined = []
    if refine_pass:
        say(f"Step 3/{steps + 1}: refine - running a scripted headless boot and recompiling the "
            "code the interpreter fallback had to run...")
        # What one run reaches through new code only shows in the next one (Local change: was a single pass).
        for _ in range(REFINE_PASSES):
            added = refine(port, exe, seeds + refined, h["size"], refined)
            if not added:
                break
            refined = sorted(refined + added)
            say(f"  {len(added)} executed entry points added (game/{REFINE_FILE}); rebuilding...")
            cmake_build(port, build, log, configure=False)
        if not refined:
            say("  nothing to add")

    gen = build / "generated" / PREFIX
    summary = {}
    for name in (f"{PREFIX}.unresolved_jumptables.log", f"{PREFIX}_dispatch_audit.log"):
        p = gen / name
        if p.exists():
            summary[name] = sum(1 for line in p.read_text(errors="replace").splitlines() if line.strip())
    decls = gen / f"{PREFIX}_decls.h"
    functions = sum(1 for l in decls.read_text(errors="replace").splitlines()
                    if l.startswith("void func_")) if decls.exists() else None
    (port / "Play.bat").write_text(PLAY_BAT, encoding="ascii")
    (port / ".titlescreen").mkdir(exist_ok=True)   # beside Play.bat, for the port's title screen
    (port / MARKER).write_text(json.dumps({
        "source_rom": str(rom), "slug": slug, "title": h["title"], "serial": h["serial"],
        "region": h["region"], "console": h["console"], "crc32": f"{h['crc32']:08X}", "size": h["size"], "image": kind,
        "sram": h["sram"], "seeds": [f"0x{s:06X}" for s in seeds],
        "refine_seeds": [f"0x{s:06X}" for s in refined], "functions": functions,
        "executable": str(exe), "generation_logs": summary,
        "built": time.strftime("%Y-%m-%d %H:%M:%S")}, indent=2), encoding="utf-8")
    say(f"Done in {time.time() - started:.0f}s.  ({functions} functions recompiled)")
    say(f"  Port folder : {port}")
    say(f"  Play it     : {port / 'Play.bat'}")
    say(f"  Executable  : {exe}")
    return exe


# -------------------------------------------------------------------- restore
# Local change (2026-12-26): a cleaned port (Clean-Ports.ps1, since removed) keeps only its program, DLLs, rom.bin and the
# player's files, all in the port folder itself. Its generated C is gone, so an update of the runner needs a recompile.
PROGRAM_FILES = ("GenesisPort.exe", "SDL3.dll", "SDL2.dll", "libgcc_s_seh-1.dll", "libstdc++-6.dll",
                 "libwinpthread-1.dll", "rom.bin")
PROJECT_ITEMS = ("game", "b", MARKER, "build.log", "CMakeLists.txt", "Play.bat", "refine-run.log")


def is_cleaned(port):
    return (port / "GenesisPort.exe").is_file() and (port / "rom.bin").is_file() and not (port / "b" / "Release" / "GenesisPort.exe").exists()


def original_rom(port, data):
    """The ROM file a port was made from: the same folder name and the same content, looked for where ROMs were dropped
    from (GENESIS_ROMS, tools/build_ports.py's folder, and the folders other ports name). Its name carries the region tag,
    which the folder's name has lost. None if it is not there."""
    folders = [os.environ.get("GENESIS_ROMS", ""), r"E:\games\recomp\_ROMS\SEGA"]
    for marker in sorted(PORTS.glob("*/" + MARKER)):
        try:
            folders.append(str(Path(json.loads(marker.read_text(encoding="utf-8"))["source_rom"]).parent))
        except (OSError, ValueError, KeyError):
            pass
    for folder in dict.fromkeys(f for f in folders if f):
        try:
            for f in Path(folder).iterdir():
                if f.suffix.lower() in EXTS and slugify(f.stem) == port.name and load_rom(f)[0] == data:
                    return f
        except (OSError, SystemExit):
            continue
    return None


def restore(port_dir, thorough=False):
    """Recompile a cleaned port beside its old program, then move the player's files to the new one. The old program stays
    playable until the new one is built and has run the scripted boot; a failure leaves the port as it was."""
    port = Path(port_dir).resolve()
    if not is_cleaned(port):
        say(f"{port.name}: not a cleaned port; left alone")
        return 0
    old_exe = port / "GenesisPort.exe"
    try:
        with old_exe.open("r+b"):   # (Windows refuses this while the game runs)
            pass
    except OSError:
        raise SystemExit(f"{port.name}: the game is running; close it first.")
    data = (port / "rom.bin").read_bytes()
    rom = original_rom(port, data)
    if rom:
        name = rom.stem
    else:
        words = re.findall(r"-(japan|usa|europe|world|korea|brazil)(?=-|$)", port.name, re.I)
        name = port.name.replace("-", " ") + (f" ({', '.join(words)})" if words else "")
        rom = port / "rom.bin"
        say(f"  NOTE: the original ROM file was not found; region from the folder's name: {words or 'none, the header is used'}")
    h = header(data, name=name)
    h["console"] = console_region(name)
    h["thorough"] = thorough

    def drop_project():
        for item in PROJECT_ITEMS:
            p = port / item
            if p.is_dir():
                shutil.rmtree(p, ignore_errors=True)
            else:
                p.unlink(missing_ok=True)

    drop_project()   # (what an interrupted restore left; a cleaned port has none of these)
    try:
        exe = make_port(port, rom, data, "raw", h)
        say("  checking the new program with the scripted boot...")
        code = boot_run(exe).returncode
        if code:
            raise SystemExit(f"{port.name}: the new program stopped in its scripted boot (exit {code}); the old one stays")
    except BaseException:
        log = port / "build.log"
        if log.is_file():
            say("  the end of its build.log:\n" + "\n".join(log.read_text(encoding="utf-8", errors="replace").splitlines()[-25:]))
        drop_project()
        raise
    release = exe.parent
    keep = {n.lower() for n in PROGRAM_FILES + PROJECT_ITEMS + (".titlescreen",)}
    moved = []
    for item in sorted(port.iterdir()):
        if item.name.lower() in keep:
            continue
        target = release / item.name
        if target.is_dir():   # (made by the scripted run; the player's own folder replaces it)
            shutil.rmtree(target)
        elif target.exists():
            target.unlink()
        shutil.move(str(item), str(target))
        moved.append(item.name)
    for n in PROGRAM_FILES:   # the old program last: until here the port still starts it
        (port / n).unlink(missing_ok=True)
    say(f"  kept: {', '.join(moved)}")
    return 0


def cmake_build(port, build, log, configure, lle=False):
    cmds = [["cmake", "--build", build, "--config", "Release", "--parallel", BUILD_JOBS]]
    if configure:
        cfg = ["cmake", "-S", port, "-B", build, "-G", GENERATOR,
               "-DCMAKE_C_COMPILER=gcc", "-DCMAKE_CXX_COMPILER=g++",
               "-DCMAKE_BUILD_TYPE=Release",
               "-DGENESIS_EXECUTION_PROFILE=" + ("lle" if lle else "hle")]
        root = mingw_root()
        if root:
            cfg.append("-DGENESIS_MINGW_ROOT=" + root.as_posix())
        sdl3 = sdl3_root()   # Local change: SDL3
        if not sdl3:
            raise SystemExit("SDL3 was not found: set GENESIS_SDL3_ROOT to a MinGW SDL3 prefix, "
                             "or put one in .local/sdl3 (include/SDL3, lib/cmake/SDL3, bin/SDL3.dll).")
        cfg.append("-DGENESIS_SDL3_ROOT=" + sdl3.as_posix())
        cmds.insert(0, cfg)
    with log.open("a", encoding="utf-8") as out:
        for cmd in cmds:
            out.write("> " + " ".join(str(c) for c in cmd) + "\n")
            out.flush()
            r = run(cmd, stdout=out, stderr=subprocess.STDOUT)
            if r.returncode:
                tail = log.read_text(encoding="utf-8", errors="replace").splitlines()[-25:]
                raise SystemExit("Build failed; see " + str(log) + "\n" + "\n".join(tail))


# --------------------------------------------------------------------- refine
REFINE_FILE = "refine.discovery.toml"
# Generic boot route: attract/title, Start through menus, then C and Right.
BOOT_SCRIPT = """WAIT 300
PRESS START 6
WAIT 240
PRESS START 6
WAIT 240
PRESS START 6
WAIT 120
PRESS C 6
WAIT 60
PRESS C 6
HOLD RIGHT
WAIT 240
EXIT 0
"""


def report_addresses(path):
    """Entry addresses from a runner coverage report (one '0x...' per line)."""
    if not path.exists():
        return set()
    return {int(m.group(1), 16) for m in re.finditer(r"^\s*0x([0-9A-Fa-f]+)\s*,", path.read_text(errors="replace"), re.M)}


def boot_run(exe):
    """Run a built port headless through BOOT_SCRIPT."""
    (exe.parent / "refine.input").write_text(BOOT_SCRIPT, encoding="ascii")
    # The scripted run must see only its script's input: a connected gamepad
    # (stick drift, or someone playing another game) would otherwise steer it.
    env = dict(os.environ, SDL_VIDEODRIVER="dummy", SDL_RENDER_DRIVER="software", SDL_AUDIODRIVER="dummy",
               SDL_VIDEO_DRIVER="dummy", SDL_AUDIO_DRIVER="dummy",   # Local change: SDL3's names too
               SDL_JOYSTICK_ALLOW_BACKGROUND_EVENTS="0")
    return subprocess.run([str(exe), "rom.bin", "--no-launcher", "--turbo", "--input-script", "refine.input"],
                          cwd=exe.parent, env=env, capture_output=True, timeout=600)


REFINE_PASSES = 3


def refine(port, exe, seeds, rom_size, before=()):
    """Run the built port headless through BOOT_SCRIPT and turn the runner's own
    executed-code evidence into discovery seeds: Tier-3 floor coverage (code the
    interpreter ran because discovery missed it) and floor-unsafe misses (code
    the interpreter could not hand back, which was skipped). Interior labels
    from floor coverage are excluded (seeding them splits the parent function);
    floor-unsafe entries are kept even when interior (see the comment below)."""
    rel = exe.parent
    reports = ("floor_coverage.toml", "floor_unsafe.toml", "interior_label_misses.toml", "dispatch_misses.toml")
    for name in reports:
        (rel / name).unlink(missing_ok=True)
    try:
        r = boot_run(exe)
        (port / "refine-run.log").write_bytes(r.stdout + r.stderr)
        if r.returncode:
            say(f"  NOTE: the refine run stopped early (exit {r.returncode}); using what it recorded. "
                f"See {port / 'refine-run.log'}")
    except subprocess.TimeoutExpired:
        say("  NOTE: the refine run timed out; using what it recorded.")
    # Floor coverage ran correctly on the interpreter: seed it, except interior
    # labels (seeding those splits the parent function). Floor-unsafe misses
    # were skipped as no-ops, which is already wrong behaviour, so they are
    # seeded even when interior: native code at that entry is the only way to
    # execute them (Landstalker's new-game graphics depend on two of them).
    found = report_addresses(rel / "floor_coverage.toml") - report_addresses(rel / "interior_label_misses.toml")
    found |= report_addresses(rel / "floor_unsafe.toml")
    new = sorted(a for a in found if a not in seeds and 0x200 <= a < rom_size and not a & 1)
    if not new:
        return []
    (port / "game" / REFINE_FILE).write_text(
        "# Executed-code evidence from a scripted headless boot (genesis_dragdrop.py refine).\n"
        "# Each address is an entry the runner's Tier-3 interpreter floor had to run (or\n"
        "# could not hand back) because static discovery missed it. Merged into this\n"
        "# game's discovery through game.toml [game].discovery_files.\n"
        "[functions]\nextra = [\n" + "".join(f"  0x{a:06X},\n" for a in sorted([*before, *new])) + "]\n",
        encoding="utf-8", newline="\n")
    toml_path = port / "game" / "game.toml"
    text = toml_path.read_text(encoding="utf-8")
    if "discovery_files" not in text:
        text = text.replace("jump_table_autodiscovery = true\n",
                            f'jump_table_autodiscovery = true\ndiscovery_files = ["{REFINE_FILE}"]\n', 1)
        toml_path.write_text(text, encoding="utf-8", newline="\n")
    return new


def play(port_dir, extra):
    port = Path(port_dir).resolve()
    exe = port / "b" / "Release" / "GenesisPort.exe"
    if not exe.exists():
        raise SystemExit(f"No built executable at {exe}; drop the ROM again to rebuild.")
    return subprocess.run([str(exe), "rom.bin", *extra], cwd=exe.parent).returncode


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = parser.add_subparsers(dest="cmd", required=True)
    r = sub.add_parser("recompile")
    r.add_argument("rom")
    r.add_argument("--no-refine", action="store_true",
                   help="skip the scripted headless boot that feeds executed code back into discovery")
    p = sub.add_parser("play")
    p.add_argument("port_dir")
    p.add_argument("extra", nargs=argparse.REMAINDER)
    m = sub.add_parser("sdl3-port", help="move a port written before the SDL3 runner to SDL3 (Local change)")
    m.add_argument("port_dir")
    c = sub.add_parser("restore", help="recompile a cleaned port from its own rom.bin, keeping the player's files (Local change)")
    c.add_argument("port_dir")
    for s in (r, c):
        s.add_argument("--thorough", action="store_true",
                       help="also search the whole image for code that nothing known leads to (see README.md, Code discovery)")
    args = parser.parse_args()
    if args.cmd == "recompile":
        recompile(args.rom, refine_pass=not args.no_refine, thorough=args.thorough)
    elif args.cmd == "sdl3-port":
        sys.exit(sdl3_port(args.port_dir))
    elif args.cmd == "restore":
        sys.exit(restore(args.port_dir, args.thorough))
    else:
        sys.exit(play(args.port_dir, args.extra))


if __name__ == "__main__":
    main()
