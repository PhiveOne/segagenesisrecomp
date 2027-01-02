"""Builds assets/toolkit.zip, the bundle NativeMD.exe carries and recompiles with. Only a developer runs this.

    python tools/make_toolkit.py [--genesis FOLDER] [--sdl SDL3-3.4.20.tar.gz]

What is in it (nothing here is needed on the player's PC afterwards):
  gcc/            the C compiler, assembler and linker of the MinGW-w64 GCC on PATH, with only the headers and libraries a port uses
  GenesisRecomp.exe   segagenesisrecomp's recompiler, which finds the 68000 code and writes it as C
  inc/            the headers the per-game C includes
  lib/            the console, the player, the compiled steps and SDL3 (linked in: a port needs no DLL), compiled once here by
                  segagenesisrecomp's own CMake rules; hle.a and lle.a are the files that differ between its two builds: recompiled
                  functions first (every game), and compiled steps alone (games whose interrupts switch tasks)
  games.txt       the games segagenesisrecomp's drop tool treats in a way of their own
  flags.txt, includes.txt, link.txt, layout.txt (the source revision, for the record)

Run it again after a change in segagenesisrecomp's runner or recompiler, then build NativeMD. Nothing in it is changed.
"""
import argparse
import os
import re
import shutil
import struct
import subprocess
import sys
import tarfile
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
WORK = ROOT / '.build'


def run(command, cwd=None, env=None):
    result = subprocess.run([str(c) for c in command], cwd=cwd, env=env, capture_output=True, text=True, errors='replace')
    if result.returncode:
        sys.exit(f'{" ".join(map(str, command))[:600]}\n{(result.stdout + result.stderr)[-4000:]}')
    return result.stdout + result.stderr


def dll_closure(exes, folders):
    """The DLLs beside GCC that these programs load, and that those load."""
    found, todo = {}, list(exes)
    while todo:
        for name in re.findall(r'DLL Name: (\S+)', run(['objdump', '-p', todo.pop()])):
            for folder in folders:
                if name.lower() not in found and (folder / name).is_file():
                    found[name.lower()] = folder / name
                    todo.append(folder / name)
    return list(found.values())


def put(path, out):
    out.parent.mkdir(parents=True, exist_ok=True)
    if not out.exists():
        shutil.copy(path, out)


def empty_cartridge():
    """A cartridge with no game in it: vectors, a header and  bra.s *  at $200."""
    vectors = struct.pack('>64I', 0xFFFE00, *[0x200] * 63)
    header = b'SEGA MEGA DRIVE '.ljust(0xF0) + b'JUE'.ljust(16)
    return (vectors + header + b'\x60\xFE').ljust(0x10000, b'\xFF')


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('--genesis', type=Path, default=ROOT.parent)
    ap.add_argument('--sdl', type=Path, default=WORK / 'SDL3-3.4.20.tar.gz', help='SDL3 3.4.20\'s source archive, from github.com/libsdl-org/SDL/releases')
    a = ap.parse_args()
    fork = a.genesis.resolve()
    sys.dont_write_bytecode = True
    sys.path.insert(0, str(fork / 'dragdrop'))
    import genesis_dragdrop as gd       # its own project files: nothing to keep in step here
    gcc = Path(shutil.which('gcc')).resolve()
    mingw = gcc.parent.parent
    WORK.mkdir(exist_ok=True)

    sdl = WORK / 'sdl3'
    if not (sdl / 'lib/libSDL3.a').is_file():
        print('SDL3 (static)...')
        with tarfile.open(a.sdl) as tar:
            tar.extractall(WORK / 'sdl-src', filter='data')
        source = next((WORK / 'sdl-src').iterdir())
        run(['cmake', '-S', source, '-B', WORK / 'sdl-build', '-G', 'Ninja', '-DCMAKE_BUILD_TYPE=Release', '-DCMAKE_C_COMPILER=gcc',
             '-DCMAKE_CXX_COMPILER=g++', '-DSDL_SHARED=OFF', '-DSDL_STATIC=ON', '-DSDL_TEST_LIBRARY=OFF'])
        run(['cmake', '--build', WORK / 'sdl-build'])
        run(['cmake', '--install', WORK / 'sdl-build', '--prefix', sdl])

    tk = WORK / 'toolkit'
    shutil.rmtree(tk, ignore_errors=True)
    for part in ('inc', 'lib'):
        (tk / part).mkdir(parents=True)

    # A port with no game in it, by the drop tool's own project file: its objects, libraries and flags are what a port is made of
    source = WORK / 'port-source'
    (source / 'game').mkdir(parents=True, exist_ok=True)
    rom = empty_cartridge()
    (source / 'game/rom.bin').write_bytes(rom)
    gd.write_project(source, 'rom.bin', gd.header(rom, '@TITLE@') | {'console': None})
    info = {}
    for kind in ('hle', 'lle'):
        print(f'Console and player ({kind})...')
        build = WORK / f'port-{kind}'
        run(['cmake', '-S', source, '-B', build, '-G', 'Ninja', '-DCMAKE_BUILD_TYPE=Release', '-DCMAKE_C_COMPILER=gcc', '-DCMAKE_CXX_COMPILER=g++',
             '-DGENESIS_BUILD_PROFILE=release', '-DGENESIS_NATIVE_IPO=OFF', f'-DGENESIS_EXECUTION_PROFILE={kind}', '-DCMAKE_EXE_LINKER_FLAGS=-static',
             f'-DGENESIS_SDL3_ROOT={sdl.as_posix()}'])
        run(['cmake', '--build', build])
        ninja = (build / 'build.ninja').read_text()
        block = next(b for b in ninja.split('\n\n') if re.search(r'^build Release/GenesisPort\.exe: ', b, re.M))
        listed = [x.replace('$:', ':') for x in re.search(r'^build [^:]*\.exe: \S+ (.*?)(?: \||$)', block, re.M)[1].split()]
        info[kind] = ([x for x in listed if x.endswith(('.obj', '.res'))], re.search(r'LINK_LIBRARIES = (.*)', block)[1].replace('$:', ':').split(), ninja, build)
    own = lambda x: '/generated/' in x or x.endswith('game_spec.c.obj')
    body = lambda kind, x: (WORK / f'port-{kind}' / x).read_bytes()[8:]     # (but the time in the header)
    hle, lle = info['hle'][0], info['lle'][0]
    game = [x for x in hle if own(x)]
    if len(game) != 35 or game != [x for x in lle if own(x)]:
        sys.exit(f"{len(game)} files are the game's own")
    if any(body('hle', x) != body('lle', x) for x in game):
        sys.exit("The game's own files differ between the two builds")
    same = [x for x in hle if x in lle and not own(x) and body('hle', x) == body('lle', x)]
    parts = {'console': ('hle', same), 'hle': ('hle', [x for x in hle if not own(x) and x not in same]), 'lle': ('lle', [x for x in lle if not own(x) and x not in same])}
    flat = WORK / 'flat'
    shutil.rmtree(flat, ignore_errors=True)
    for name, (kind, files) in parts.items():
        print(f'  {name}: {len(files)} files' + ('' if name == 'console' else ' (' + ', '.join(re.sub(r'\.obj$', '', Path(x).name) for x in files) + ')'))
        (flat / name).mkdir(parents=True)
        for number, x in enumerate(files):
            shutil.copy(WORK / f'port-{kind}' / x, flat / name / f'{number:03d}-{Path(x).name.rsplit(".", 1)[0]}.o')
        run(['ar', 'rcs', tk / f'lib/{name}.a', *sorted((flat / name).iterdir())])
    run(['gcc', '-std=gnu11', '-O2', '-Wall', '-Werror', '-c', ROOT / 'runtime/console_window.c', '-o', tk / 'lib/console_window.o'])

    # Its libraries: a copy of each that is not GCC's own, named by the linker in the same order
    _, libraries, ninja, build = info['hle']
    if [Path(x).name for x in libraries] != [Path(x).name for x in info['lle'][1]]:
        sys.exit('The two builds link different libraries')
    wanted = []
    for x in libraries:
        if x.endswith('.a'):
            path = Path(x) if Path(x).is_absolute() else build / x
            put(path, tk / 'lib' / path.name)
            if (tk / 'lib' / path.name).stat().st_size != path.stat().st_size:
                sys.exit(f'Two libraries are named {path.name}')
            wanted.append(f'lib/{path.name}')
        else:
            wanted.append(x)
    run(['strip', '-g', *(tk / 'lib').iterdir()])

    # How the game's own files are compiled: the project's flags
    def flags_of(name):
        block = next(b for b in ninja.split('\n\n') if re.search(rf'^build \S*{re.escape(name)}\.obj: ', b, re.M))
        value = lambda k: (re.search(rf'^  {k} = (.*)$', block, re.M) or [None, ''])[1].replace('$:', ':').split()
        return value('DEFINES'), [f for f in value('FLAGS') if not f.startswith('-ffile-prefix-map')], value('INCLUDES')
    defines, flags, includes = flags_of('game_part00.c')
    if any(flags_of(Path(x).name[:-4]) != (defines, flags, includes) for x in game):
        sys.exit('Some of the game\'s files have flags of their own')
    (tk / 'flags.txt').write_text('\n'.join([*flags, *(d for d in defines if '"' not in d), '-w']) + '\n')

    # Every header those files include: the runner's go to inc/, GCC's keep their places
    print('Headers...')
    for name in ('game_part00.c', 'game_dispatch.c', 'game_layout.c', 'game_spec.c'):
        file = source / 'game' / name if name == 'game_spec.c' else build / 'generated/game' / name
        deps = run(['gcc', '-M', *flags, *(d for d in defines if '"' not in d), *includes, file])
        for dep in re.split(r'(?<!\\)\s+', deps.replace('\\\n', ' ').split(': ', 1)[1].strip()):
            path = Path(dep.replace('\\ ', ' ')).resolve()
            if path.suffix == '.c' or path.name == 'game_decls.h':
                continue
            if path.is_relative_to(mingw):
                put(path, tk / 'gcc' / path.relative_to(mingw))
            elif path.is_relative_to(fork):
                put(path, tk / 'inc' / path.relative_to(fork))
            else:
                sys.exit(f'A header from an unexpected place: {path}')
    used = []
    for x in includes:
        path = Path(re.sub('^-I', '', x)).resolve()
        if path.is_relative_to(fork) and (tk / 'inc' / path.relative_to(fork)).is_dir():
            used.append((Path('inc') / path.relative_to(fork)).as_posix())
    (tk / 'includes.txt').write_text('\n'.join(dict.fromkeys(used)) + '\n')

    print('Recompiler...')
    recompiler = build / 'GenesisRecomp.exe'
    put(recompiler, tk / 'GenesisRecomp.exe')
    run(['strip', tk / 'GenesisRecomp.exe'])
    if dll_closure([tk / 'GenesisRecomp.exe'], [gcc.parent]):
        sys.exit('The recompiler needs a DLL')

    # GCC itself: the driver, the C compiler, the assembler and the linker, and their DLLs
    print('Compiler...')
    libexec = Path(run(['gcc', '-print-prog-name=cc1']).strip()).resolve().parent
    target_bin = mingw / 'x86_64-w64-mingw32/bin'
    places = {gcc.parent: [gcc], libexec: [libexec / 'cc1.exe', libexec / 'collect2.exe'], target_bin: [target_bin / 'as.exe', target_bin / 'ld.exe']}
    for folder, exes in places.items():
        for path in [*exes, *dll_closure(exes, [folder, gcc.parent])]:
            out = tk / 'gcc' / folder.relative_to(mingw) / path.name
            put(path, out)
            if path.suffix == '.exe':
                run(['strip', out])

    # What the linker is given after the game's own objects (the engine whole: as many files as in the drop tool's ports)
    link = ['-Llib', '-Wl,--whole-archive', 'lib/console.a', 'lib/@BUILD@.a', '-Wl,--no-whole-archive', 'lib/console_window.o', *wanted,
            '-static', '-static-libgcc', '-lstdc++', '-s', '-Wl,--gc-sections', '-Wl,--disable-dynamicbase', '-Wl,--subsystem,windows',
            '-Wl,--wrap=console_capture_install', '-Wl,--wrap=app_config_save']      # (runtime/console_window.c)
    if '--disable-dynamicbase' not in ninja:
        sys.exit('The project no longer links at a fixed address')
    (tk / 'link.txt').write_text('\n'.join(link) + '\n')
    print('Libraries...')
    probe = WORK / 'probe'
    shutil.rmtree(probe, ignore_errors=True)
    probe.mkdir()
    for kind in ('hle', 'lle'):
        (probe / 'link.rsp').write_text('\n'.join(x.replace('@BUILD@', kind) for x in link))
        trace = run(['gcc', '-o', probe / f'{kind}.exe', *(WORK / 'port-hle' / x for x in game), '-fno-lto', '-fno-use-linker-plugin', f'@{probe / "link.rsp"}', '-Wl,--verbose'], cwd=tk)
        for path in map(Path, re.findall(r'^attempt to open (.*?) succeeded$', trace, re.M)):
            path = path.resolve() if path.is_absolute() else (tk / path).resolve()
            if path.is_relative_to(mingw) and path.name != 'default-manifest.o':    # (the engine has a manifest of its own)
                put(path, tk / 'gcc' / path.relative_to(mingw))
        if dll_closure([probe / f'{kind}.exe'], [gcc.parent]):
            sys.exit('A port needs a DLL')

    # The games the drop tool treats in a way of their own, by CRC32: those that need the second build, and what a cartridge's boot ROM leaves
    (tk / 'games.txt').write_text(''.join([*(f'lle {crc:08X} {why}\n' for crc, why in gd.INTERPRETED_GAMES.items()),
        *(f'ram {crc:08X} {at:06X} {data.hex()}\n' for crc, (_, writes) in gd.BOOT_RAM.items() for at, data in writes)]), encoding='utf-8')
    revision = subprocess.run(['git', '-C', str(fork), 'describe', '--always', '--dirty'], capture_output=True, text=True).stdout.strip()
    (tk / 'layout.txt').write_text(f'segagenesisrecomp {revision}\n')

    print('Packing...')
    files = sorted(p for p in tk.rglob('*') if p.is_file())
    target = ROOT / 'assets/toolkit.zip'
    temporary = target.with_suffix('.tmp')
    with zipfile.ZipFile(temporary, 'w', zipfile.ZIP_LZMA) as z:
        for path in files:
            entry = zipfile.ZipInfo(path.relative_to(tk).as_posix(), (2026, 1, 1, 0, 0, 0))
            entry.compress_type = zipfile.ZIP_LZMA
            z.writestr(entry, path.read_bytes())
    os.replace(temporary, target)
    print(f'{target}: {len(files)} files, {sum(p.stat().st_size for p in files) / 1e6:.0f} MB, packed {target.stat().st_size / 1e6:.0f} MB')


if __name__ == '__main__':
    main()
