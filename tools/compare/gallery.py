"""Generate a local gallery from the raw-frame reports. No remote dependencies."""
import csv
import json
import os
from html import escape
from pathlib import Path
from statistics import mean

folder = Path(os.getenv('BV_REPORT', 'comparison-fx'))
runs = json.loads((folder/'results.json').read_text())
with (folder/'delta.csv').open() as f:
    rows = list(csv.DictReader(f))

def score(items, key):
    return mean(float(r[key]) for r in items)

def graph(items, key, color):
    coords = ' '.join(f"{r['frame']},{100-100*float(r[key]):.2f}" for r in items)
    return f'<polyline points="{coords}" fill="none" stroke="{color}" stroke-width="1.5" vector-effect="non-scaling-stroke"/>'

page = f'''<!doctype html><html lang="ro"><meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>BelViz · {'Analiză audio' if folder.name=='comparison-audio' else 'Grilă și feedback' if folder.name=='comparison-grid' else 'Feedback MilkDrop'}</title>
<style>
*{{box-sizing:border-box}}body{{background:#111620;color:#f8f9ff;font:16px/1.5 system-ui;max-width:1540px;padding:2%;margin:auto}}
h1,h2{{letter-spacing:-.035em;margin:8px 0}}h1{{font-size:clamp(25px,4vw,48px)}}h2{{font-size:clamp(20px,3vw,30px)}}
p,small{{color:#bcc8d9}}a{{color:#82e6d0;text-decoration:none}}nav{{display:flex;gap:24px;flex-wrap:wrap}}
article{{margin:40px 0;border-top:1px solid #485366;padding-top:12px}}img{{display:block;width:100%;margin-top:16px}}img:hover{{outline:1px solid #546788}}
svg{{display:block;width:100%;height:100px;background:#0b0f17;border-bottom:1px solid #637186}}b{{color:#aac6ff}}em{{font-style:normal;color:#f6ba82}}
</style>
<small>APPLE M1 &nbsp; / &nbsp; PROJECTM 4.2.0 &nbsp; / &nbsp; BELVIZ</small>
<h1>Aderrasi · {'Analiză audio' if folder.name=='comparison-audio' else 'Grilă și feedback' if folder.name=='comparison-grid' else 'Feedback MilkDrop'}</h1>
<p>SSIM RGB mediu &nbsp; <em>{score(rows,'ssim_old'):.4f} anterior</em> → <b>{score(rows,'ssim_new'):.4f} actual</b> &nbsp; · &nbsp; MAE {score(rows,'mae_old'):.2f} → {score(rows,'mae_new'):.2f} &nbsp; · &nbsp; {len(rows)} perechi de cadre</p>
<nav><a href="index.html">Player cadru cu cadru</a><a href="delta.csv">Diferențe CSV</a><a href="timpi.csv">Timpi CSV</a></nav>
<p>Fiecare captură prezintă projectM, versiunea anterioară BelViz și versiunea actuală. Apasă imaginea pentru rezoluția integrală. Graficele arată SSIM între 0 și 1 pe cele șase secunde. Valorile mai mari indică similitudine structurală mai bună. Pentru eroarea RGB medie (MAE, 0–255), valorile mai mici sunt mai bune.</p>'''
for i, run in enumerate(runs, 1):
    samples = [r for r in rows if r['preset']==run['name']]
    assert len(samples)==360
    page += f'''<article><h2>{i:02} · {escape(run["name"])}</h2>
    <p>SSIM &nbsp; <em>{score(samples,'ssim_old'):.4f} anterior</em> → <b>{score(samples,'ssim_new'):.4f} actual</b> &nbsp; · &nbsp; MAE {score(samples,'mae_old'):.2f} → {score(samples,'mae_new'):.2f} &nbsp; · &nbsp; projectM {run["pm"]} FPS &nbsp; · &nbsp; BelViz {run["bv"]} FPS &nbsp; · &nbsp; <a href="{i}.mp4">Video cu sunet</a></p>
    <svg viewBox="0 0 359 100" preserveAspectRatio="none" role="img" aria-label="SSIM pe cadru">
    {graph(samples,'ssim_old','#f6ba82')}{graph(samples,'ssim_new','#aac6ff')}</svg>'''
    for n in (120,300):
        src = f'delta-{i}-{n}.png'
        assert (folder/src).is_file()
        page += f'<a href="{src}"><img src="{src}" alt="Comparație la {n//60} secunde"></a>'
    page += '</article>'
page += '''<p>640 × 360 pe motor. Același PCM stereo la 48 kHz, sec. 30–36 din „Marele Premiu al Romaniei”. Timp simulat la 60 Hz. SSIM și MAE calculate pe RGB înainte de compresie. FPS fără VSync, mediana a trei runde separate cu sincronizare GPU pe cadru. Sunt excluse primele 60 de cadre din fiecare măsurare de viteză. Presetările au mv_a=0. Vectorii sunt testați separat.</p></html>'''
(folder/'galerie.html').write_text(page)
