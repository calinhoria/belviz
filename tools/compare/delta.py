"""Compare two runs that used identical reference frames."""
import csv, json
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont
import numpy as np
import os
old,new=Path(os.environ.get('BV_BASELINE','comparison-wave' if os.getenv('BV_REPORT')=='comparison-fx' else 'comparison')),Path(os.getenv('BV_REPORT','comparison-wave'))
before,after=[list(csv.DictReader((p/'cadre.csv').open())) for p in (old,new)]
assert len(before)==len(after)==1800
font=lambda n:ImageFont.truetype('/System/Library/Fonts/Supplemental/Arial Bold.ttf',n)
bg='#111620'
colors=['#6ae5cc','#f6ba82','#aac6ff']
sheet=Image.new('RGB',(1216,1320),bg)
d=ImageDraw.Draw(sheet)
d.text((8,9),'Aderrasi    /    5,00 s    /    cadru 300',font=font(25),fill='white')
for j,label in enumerate(['projectM 4.2.0','BelViz anterior','BelViz actual']):
    d.text((8+j*402,52),label,fill=colors[j],font=font(20))
with (new/'delta.csv').open('w') as f:
    writer=csv.writer(f)
    writer.writerow('preset,frame,time_s,ssim_old,ssim_new,delta_ssim,mae_old,mae_new,delta_mae'.split(','))
    for a,b in zip(before,after):
        assert all(a[k]==b[k] for k in ('preset','frame','time_s','pm_mean_rgb'))
        row=[a[k] for k in ('preset','frame','time_s')]
        for key in ('ssim_rgb','mae_rgb'):
            x,y=float(a[key]),float(b[key])
            row.extend([x,y,round(y-x,6)])
        writer.writerow(row)
for i,mode in enumerate([5,7,6,2,0]):
    for n in (120,300):
        filename=f'{i+1}-{n}.png'
        prev,current=[Image.open(p/filename) for p in (old,new)]
        ref=prev.crop((12,86,652,446))
        assert ref.tobytes()==current.crop((12,86,652,446)).tobytes()
        pics=[ref,prev.crop((660,86,1300,446)),current.crop((660,86,1300,446))]
        a,b=before[i*360+n],after[i*360+n]
        title=f"{a['preset']}    /    Mod {mode}    /    {n/60:.2f} s"
        panel=Image.new('RGB',(1952,454),bg)
        draw=ImageDraw.Draw(panel)
        draw.text((8,5),title,font=font(26),fill='white')
        for j,label in enumerate(['projectM 4.2.0','BelViz anterior    /    SSIM '+a['ssim_rgb'],'BelViz actual    /    SSIM '+b['ssim_rgb']]):
            draw.text((8+648*j,48),label,font=font(20),fill=colors[j])
            panel.paste(pics[j],(8+648*j,85))
            if n==300:
                y=85+246*i
                sheet.paste(pics[j].resize((396,223),Image.Resampling.LANCZOS),(8+402*j,y+22))
                d.text((8,y),title,font=font(16),fill='white')
        panel.save(new/('delta-'+filename))
sheet.save(new/'moduri.jpg',quality=96,subsampling=0)
for k in ('ssim_rgb','mae_rgb'):
    x,y=[np.array([float(a[k]) for a in rows]) for rows in (before,after)]
    print(k,x.mean(),y.mean(),(y.mean()/x.mean()-1)*100, 'higher',sum(y>x))
legacy=Path('target/wave-test/legacy.rgba')
if legacy.exists() and new.name=='comparison-wave':
    def read(path):
        return np.memmap(path,dtype='uint8',mode='r',shape=(360,360,640,4))[300,:,:,:3]
    a,b=read('target/compare/0-bv.rgba'),read(legacy)
    mask=np.any(a!=b,axis=2)
    y,x=np.indices(mask.shape)
    print('changed pixels',mask.sum(),'outside triangle',np.sum(mask & (2*(y+0.5)/360>(x+0.5)/640)))
    panel=Image.new('RGB',(1304,410),bg)
    for j,label in enumerate(['Înainte   /   Airhandler, 5 s','După   /   doar corecția postprocesării']):
        ImageDraw.Draw(panel).text((8+648*j,9),label,font=font(21),fill=colors[j])
        panel.paste(Image.fromarray([a,b][j]),(8+648*j,42))
    panel.save(new/'decupaj.png')
