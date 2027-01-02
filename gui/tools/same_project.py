"""Holds the project files NativeMD writes (cargo test project_files) against those of segagenesisrecomp's drop tool.

    python tools/same_project.py ROMS WRITTEN FORK"""
import re,sys,tempfile,tomllib
from pathlib import Path
ROMS,OURS=Path(sys.argv[1]),Path(sys.argv[2]); sys.path.insert(0,str(Path(sys.argv[3])/'dragdrop')); sys.dont_write_bytecode=True
import genesis_dragdrop as gd
def facts(toml,c):
    t=tomllib.loads(toml)
    call=lambda n:(m:=re.search(r'%s\(void\)\s*\{[^}]*?0x([0-9A-F]+)u?\)'%n,c)) and int(m[1],16)
    f=lambda n:(m:=re.search(r"\.%s\s*=\s*([^,]+),"%n,c)) and m[1].strip()
    num=lambda n:int(f(n).rstrip('uU'),16)
    return dict(stack=t['ram_layout'],auto=t['game'],seeds=sorted(set(t['functions']['extra'])),crc=num('expected_rom_crc32'),size=num('expected_rom_size'),region=f('console_region'),
        vblank=bool(f('call_vblank') not in (None,'NULL')),hblank=bool(f('call_hblank') not in (None,'NULL')),addresses=sorted(int(a,16) for a in re.findall(r'recomp_call_addr\((?:\(uint32_t\))?0x([0-9A-Fa-f]+)',c)))
n=bad=0
for o in sorted(OURS.glob('*.toml')):
    rom=next(r for r in ROMS.iterdir() if r.stem==o.stem); data,_=gd.load_rom(rom); h=gd.header(data,name=rom.stem); h['console']=gd.console_region(rom.stem)
    with tempfile.TemporaryDirectory() as d:
        (Path(d)/'game').mkdir(); gd.say=lambda *a:None; gd.write_project(Path(d),'rom.bin',h)
        theirs=facts((Path(d)/'game/game.toml').read_text('utf-8'),(Path(d)/'game/game_spec.c').read_text('utf-8'))
    ours=facts(o.read_text('utf-8'),o.with_suffix('.c').read_text('utf-8')); n+=1
    diff={k:(theirs[k],ours[k]) for k in ours if ours[k]!=theirs[k]}
    if diff: bad+=1; print(o.stem,diff)
print(n,'games,',bad,'differ')
