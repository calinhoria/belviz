import os
from pathlib import Path
import subprocess as sp
import re,csv,json
import numpy as np
from PIL import Image,ImageDraw,ImageFont
root=Path(os.getenv('BV_REPORT','comparison'))
root.mkdir(exist_ok=True)
work=Path(os.getenv('BV_WORK','target/compare'))
fonts='/System/Library/Fonts/Supplemental/Arial'
font=lambda n,b=False:ImageFont.truetype(fonts+(' Bold' if b else '')+'.ttf',n)
records=[]
frames=[]
times=[]
sheet=Image.new('RGB',(1328,1290),'#10141c')
for i,preset in enumerate(sorted(Path('examples').glob('Aderrasi - *.milk'))[:5]):
    name=preset.stem.split(' - ',1)[1]
    args=['ffmpeg','-loglevel','error','-y']
    images=[]
    timing=[]
    fps=[]
    for key in ['pm','bv']:
        stem=work/f'{i}-{key}'
        raw=str(stem)+'.rgba'
        args+=['-f','rawvideo','-pix_fmt','rgba','-s','640x360','-framerate','60','-i',raw]
        images.append(np.memmap(raw,dtype=np.uint8,mode='r',shape=(360,360,640,4)))
        runs=np.array([np.loadtxt(f'{stem}.{j}.txt') for j in range(1,4)])
        assert runs.shape==(3,360) and np.all(runs>0)
        timing.append(runs)
        fps.append(np.median(1000/runs[:,60:].mean(axis=1)))
    stats=work/f'{i}.ssim'
    sp.run(args+['-filter_complex',f'[0:v]format=gbrp[a];[1:v]format=gbrp[b];[a][b]ssim=stats_file={stats}','-f','null','-'],check=True)
    ssim=[float(x) for x in re.findall(r'All:([-0-9.]+)',stats.read_text())]
    assert len(ssim)==360 and 'R:' in stats.read_text()
    errors=[]
    for n in range(360):
        a,b=[x[n,:,:,:3] for x in images]
        mae=np.abs(a.astype(np.int16)-b).mean()
        errors.append(mae)
        frames.append([name,n,round(n/60,6),ssim[n],round(mae,4),round(a.mean(),3),round(b.mean(),3)])
        for j in range(3):
            times.append([name,n,j+1,int(n<60),*[round(t[j,n],6) for t in timing]])
    r=dict(name=name,pm=round(fps[0],1),bv=round(fps[1],1),ssim=round(np.mean(ssim),4),mae=round(np.mean(errors),2),p95=[round(np.percentile(t[:,60:],95),3) for t in timing])
    records.append(r)
    print(r,flush=True)
    for k,n in enumerate([120,300]):
        panel=Image.new('RGB',(1312,460),'#10141c')
        d=ImageDraw.Draw(panel)
        d.text((12,10),f'{i+1:02}   Aderrasi   /   {name}',font=font(22,True),fill='white')
        d.text((1299,12),f'{n/60:.2f} s    /    cadru {n}    /    SSIM RGB  {ssim[n]:.3f}',anchor='ra',font=font(18),fill='#b4c3d6')
        for j,(engine,color) in enumerate([('projectM   /   OpenGL','#65dfc2'),('BelViz   /   Metal','#9ab8ff')]):
            x=12+j*648
            d.text((x,54),engine,font=font(19,True),fill=color)
            d.text((x+640,55),f'{fps[j]:.1f} FPS',font=font(18,True),anchor='ra',fill=color)
            panel.paste(Image.fromarray(images[j][n]).convert('RGB'),(x,86))
        panel.save(root/f'{i+1}-{n}.png')
        sheet.paste(panel.resize((656,230),Image.Resampling.LANCZOS),(8+k*656,58+i*246))
    sp.run(args+['-f','f32le','-ar','48000','-ac','2','-i',str(work/'music.f32'),'-filter_complex','[0:v][1:v]hstack=inputs=2[v]','-map','[v]','-map','2:a','-c:v','libx264','-preset','veryfast','-crf','15','-pix_fmt','yuv420p','-g','30','-c:a','aac','-b:a','192k','-movflags','+faststart',str(root/f'{i+1}.mp4')],check=True)
d=ImageDraw.Draw(sheet)
d.text((14,12),'Aderrasi    /    projectM   +   BelViz',font=font(26,True),fill='white')
d.text((1310,16),'Apple M1     /     640 × 360     /     60 Hz     /     2 s   +   5 s',anchor='ra',font=font(20),fill='#c7d7e9')
sheet.save(root/'capturi.jpg',quality=95,subsampling=0)
for file,header,rows in [('cadre','preset,frame,time_s,ssim_rgb,mae_rgb,pm_mean_rgb,bv_mean_rgb',frames),('timpi','preset,frame,run,warmup,pm_ms,bv_ms',times)]:
    with open(root/(file+'.csv'),'w') as f:
        writer=csv.writer(f)
        writer.writerow(header.split(','))
        writer.writerows(rows)
(root/'results.json').write_text(json.dumps(records,indent=2))
