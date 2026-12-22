from pathlib import Path
import numpy as np
root=Path('target/audio-test')
a,b=[np.fromfile(root/name,dtype='<f4').reshape(360,1992) for name in ('pm.bin','rust.bin')]
d=np.abs(a-b)
for label,values in [('levels',d[:,:8]),('fft',d[:,8:1032]),('wave',d[:,1032:])]:
    print(label,values.max(),values.mean(),np.sum(values>0.001))
print(a[1,:8],b[1,:8])
assert np.isfinite(d).all()
names = 'bass mid treb bass_att mid_att treb_att vol vol_att'.split()
header = ['frame'] + [f'{engine}_{name}' for engine in ('pm','rust','error') for name in names]
header += ['fft_max_error','waveform_max_error']
report = Path('comparison-audio')
report.mkdir(exist_ok=True)
np.savetxt(report/'audio.csv', np.column_stack((np.arange(len(a)), a[:,:8], b[:,:8],
           d[:,:8], d[:,8:1032].max(axis=1), d[:,1032:].max(axis=1))),
           delimiter=',', header=','.join(header), comments='', fmt='%.9g')
assert d[:,:8].max() < .002 and d[:,8:1032].max() < .0001 and not d[:,1032:].any()
