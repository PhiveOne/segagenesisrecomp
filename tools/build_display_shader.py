"""Compile the runner's display shader (runner/video/shaders/display.hlsl) into runner/video/genesis_display_shader.h.

Local change (segagenesisrecomp-fork, 2026-12-24): the recomp family's script (nmk-recomp), with this tree's paths. Written after pcenginerecomp's scripts/build_display_shader.py (MIT, Copyright (c) 2026 Carl Prewitt Jr.
and PC Engine Recomp contributors; licenses/pcenginerecomp-MIT.md), with the same dxc options: SPIR-V for Vulkan 1.0
and DXIL, pixel shader 6.0. The header holds C arrays of 32-bit words (Vulkan wants the SPIR-V 4-byte aligned).

    python tools/build_display_shader.py [--dxc PATH] [--check]
    python tools/build_display_shader.py --from-pce C:/agent/pcenginerecomp/runtime/include/pce/display_shader_data.hpp

--from-pce copies pcenginerecomp's compiled bytes instead of compiling (no dxc needed): how the header was first made.
"""
import argparse
import re
import subprocess
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SOURCE = ROOT / 'runner/video/shaders/display.hlsl'
HEADER = ROOT / 'runner/video/genesis_display_shader.h'

INTRO = '''/* genesis_display_shader.h - the runner's display shader (runner/video/shaders/display.hlsl, pcenginerecomp's) compiled
 * to SPIR-V (Vulkan 1.0) and DXIL (Direct3D 12) by tools/build_display_shader.py: do not edit; run that script again.
 * Local change (2026-12-24, SDL3_UPGRADE.md rule 6): the recomp family's compiled shader, the same bytes as theirs.
 * Shader: MIT, Copyright (c) 2026 Carl Prewitt Jr. and PC Engine Recomp contributors (licenses/pcenginerecomp-MIT.md).
 * 32-bit little-endian words, so the SPIR-V is 4-byte aligned. */'''


def render(spirv: bytes, dxil: bytes) -> bytes:
    lines = [INTRO, '#ifndef GENESIS_DISPLAY_SHADER_H', '#define GENESIS_DISPLAY_SHADER_H', '', '#include <stdint.h>', '']
    for name, code in (('spirv', spirv), ('dxil', dxil)):
        if len(code) % 4:
            code += b'\0' * (4 - len(code) % 4)
        words = [int.from_bytes(code[i:i + 4], 'little') for i in range(0, len(code), 4)]
        lines.append(f'static const uint32_t genesis_display_shader_{name}[{len(words)}] = {{')
        lines.extend('    ' + ', '.join(f'0x{w:08x}u' for w in words[i:i + 8]) + ','
                     for i in range(0, len(words), 8))
        lines.append('};')
    lines += ['', '#endif', '']
    return '\n'.join(lines).encode('utf-8')


def compile_with_dxc(dxc: str) -> tuple:
    out = []
    with tempfile.TemporaryDirectory() as directory:
        for name, options in (('spirv', ['-spirv', '-fspv-target-env=vulkan1.0', '-D', 'PCE_SPIRV=1']), ('dxil', [])):
            target = Path(directory) / name
            subprocess.run([dxc, '-T', 'ps_6_0', '-E', 'main', '-O3', '-Qstrip_debug', *options, '-Fo', str(target),
                            str(SOURCE)], check=True)
            out.append(target.read_bytes())
    return tuple(out)


def from_pce(path: Path) -> tuple:
    text = path.read_text(encoding='utf-8')
    arrays = dict(re.findall(r'unsigned char (\w+)\[\] = \{(.*?)\};', text, re.S))
    return tuple(bytes(int(b, 16) for b in re.findall(r'0x[0-9a-fA-F]{2}', arrays[n])) for n in ('spirv', 'dxil'))


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('--dxc', default='dxc')
    parser.add_argument('--from-pce', type=Path, help="pcenginerecomp's display_shader_data.hpp")
    parser.add_argument('--check', action='store_true', help='compare without writing')
    args = parser.parse_args()
    content = render(*(from_pce(args.from_pce) if args.from_pce else compile_with_dxc(args.dxc)))
    if args.check:
        if HEADER.read_bytes() != content:
            raise SystemExit('genesis_display_shader.h differs')
    else:
        HEADER.write_bytes(content)


if __name__ == '__main__':
    main()
