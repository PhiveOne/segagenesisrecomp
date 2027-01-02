"""Ports of the same games made in different ways, one folder of them for each: played on input none was made from.

    python tools/unseen.py SECONDS PORTS [PORTS ...]

For each port: own, the share of the 68000's instructions in functions made for them; nat, all compiled code; whether the compiled steps and the
interpreters give the same pictures, sound and memory; how many different pictures there were, and the frame of the last new one (a game that
stops working shows it there); how it ended."""
import os,random,re,shutil,subprocess,sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
SECONDS,SETS=int(sys.argv[1]),[Path(a) for a in sys.argv[2:]]; W=Path(__file__).resolve().parents[1]/'.build'/'unseen'
FRAMES=SECONDS*60
def route():
    r=random.Random(4711); s='WAIT 260\n'; at=260
    for b in ['START','WAIT','START','START','C','START','A','START']:
        s+=(f'PRESS {b} 5\n' if b!='WAIT' else '')+'WAIT 110\n'; at+=110
    while at<FRAMES-150:
        b,h,w=r.choice(['RIGHT','RIGHT','LEFT','UP','DOWN','A','B','C','B','C','START']),r.choice([5,20,60,100]),r.choice([3,8,30])
        s+=f'PRESS {b} {h}\nWAIT {h+w}\n'; at+=h+w
    return s+f'WAIT {max(1,FRAMES-at-2)}\nDUMP_RAM ram.bin\nDUMP_VRAM vram.bin\nWAIT 2\nEXIT 0\n'
ENV=dict(os.environ,SDL_VIDEODRIVER='dummy',SDL_AUDIODRIVER='dummy',SDL_VIDEO_DRIVER='dummy',SDL_AUDIO_DRIVER='dummy',SDL_RENDER_DRIVER='software')
def run(job):
    port,steps=job; d=W/f'{port.parent.parent.name}-{port.parent.name}-{port.name}-{steps}'[-150:]; shutil.rmtree(d,ignore_errors=True); d.mkdir(parents=True)
    exe=next(p for p in port.iterdir() if p.suffix=='.exe')
    for f in (exe,port/'rom.bin'): os.link(f,d/f.name) if f.drive==d.drive else shutil.copy(f,d)
    (d/'r.input').write_text(route())
    try: p=subprocess.run([str(d/exe.name),'rom.bin','--no-launcher','--turbo','--hash-frames','1','--wav','NUL','--input-script','r.input'],cwd=d,env={**ENV,'GENESIS_STEPS':steps},capture_output=True,text=True,errors='replace',timeout=300)
    except subprocess.TimeoutExpired: return None
    e=p.stderr; n=lambda pat:int((re.search(pat,e) or [0,0])[1]); hashes=re.findall(r'\[FBHASH\].*hash=(\w+)',e); seen=set(); last=0
    for i,h in enumerate(hashes):
        if h not in seen: seen.add(h); last=i
    nat,intp=n(r'processor=M68000.* native=(\d+)'),n(r'processor=M68000.* interpreted=(\d+)'); gen=n(r'run by them: (\d+)')
    zn,zi=n(r'processor=Z80.* native=(\d+)'),n(r'processor=Z80.* interpreted=(\d+)')
    data=[hashes,re.findall(r'WAV capture stopped.*',e),*[(d/f).read_bytes() if (d/f).exists() else None for f in ('ram.bin','vram.bin')]]
    said=[l for l in e.splitlines() if re.search('watchdog|fatal|crash|panic|unhandled',l,re.I)][:1]
    shutil.rmtree(d,ignore_errors=True)
    return dict(code=p.returncode,own=100*(nat-gen)/max(1,nat+intp),nat=100*(nat+zn)/max(1,nat+intp+zn+zi),pictures=len(seen),last=last,frames=len(hashes),data=data,said=said)
if __name__=='__main__':
    games=sorted(set.intersection(*[{p.name for p in s.iterdir() if p.is_dir()} for s in SETS]))
    jobs=[(s/g,k) for g in games for s in SETS for k in '10']
    with ThreadPoolExecutor(24) as x: res=dict(zip(jobs,x.map(run,jobs)))
    bad=0; total=[0]*len(SETS)
    for g in games:
        line=''
        for i,s in enumerate(SETS):
            a,b=res[s/g,'1'],res[s/g,'0']
            if not a or not b: line+=' | TIMED OUT'; bad+=1; continue
            same=a['data']==b['data']; bad+=not same; total[i]+=a['own']
            line+=f" | own {a['own']:7.3f} nat {a['nat']:8.4f} {'same' if same else 'DIFFERS'} pics {a['pictures']:5} last {a['last']:5}/{a['frames']} {'' if a['code']==0 else 'EXIT %#x'%(a['code']&0xffffffff)} {' '.join(a['said'])[:90]}"
        print(g[:38].ljust(38)+line)
    print(len(games),'games,',bad,'differ or hang; mean own',['%.3f'%(t/max(1,len(games))) for t in total])
