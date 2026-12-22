import os
from pathlib import Path
import subprocess as sp
work=Path(os.getenv('BV_WORK','target/compare'))
presets=sorted(Path('examples').glob('Aderrasi - *.milk'))[:5]
engines={'pm':Path('target/compare/projectm'),'bv':Path('target/release/examples/compare_belviz')}
for run in range(4):
    for i,p in enumerate(presets):
        for key in list(engines)[::1 if (run+i)%2==0 else -1]:
            if run==0 and key=='pm' and os.getenv('BV_FIXED_PM'):
                assert (work/f'{i}-pm.rgba').stat().st_size==640*360*4*360
                continue
            stem=work/f'{i}-{key}'
            print(run,p.name,key,flush=True)
            with open(f'{stem}.{run}.log','w') as err,open(f'{stem}.{run}.txt','w') as out:
                sp.run([engines[key],p,work/'music.f32',str(stem)+'.rgba' if run==0 else '-'],stdout=out,stderr=err,check=True)
            if not run:
                assert Path(f'{stem}.rgba').stat().st_size==640*360*4*360
