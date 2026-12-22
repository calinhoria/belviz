import os
from pathlib import Path
import json,csv
root=Path(os.getenv('BV_REPORT','comparison'))
data=json.loads((root/'results.json').read_text())
rows=list(csv.DictReader((root/'cadre.csv').open()))
for r in data:
    r['frames']=[[float(x['ssim_rgb']),float(x['mae_rgb'])] for x in rows if x['preset']==r['name']]
    assert len(r['frames'])==360
(root/'index.html').write_text('''<!doctype html><html lang="ro"><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<title>Aderrasi • projectM și BelViz</title>
<style>
*{box-sizing:border-box}body{background:#10141c;color:#e8eef8;font:16px/1.5 system-ui;margin:2% auto;padding:0 2%;max-width:1340px}h1{font-size:clamp(22px,3vw,34px);letter-spacing:-.04em;margin-bottom:0}p{color:#b7c5d9}section,nav{display:flex;align-items:center;gap:12px;flex-wrap:wrap;margin:15px 0}video,input{width:100%;display:block}button,select,a{color:#b4ceff;font:inherit;background:#182233;border:1px solid #35435c;padding:6px 12px;border-radius:7px;max-width:100%}button,select{cursor:pointer}a{text-decoration:none}a:hover,button:hover{background:#293b52}b{color:#65dfc2}strong{color:#a7c7ff}header{display:grid;grid-template-columns:1fr 1fr;padding:10px 0}output{font-variant-numeric:tabular-nums}input{accent-color:#65dfc2}small{color:#a7b6cf}
</style>
<h1>Aderrasi &nbsp; / &nbsp; projectM și BelViz</h1>
<p>Apple M1 · 640 × 360 pe motor · 60 cadre/s · Marele Premiu al Romaniei, sec. 30–36</p>
<nav><select id="sel" aria-label="Presetare"></select><span id="summary"></span></nav>
<header><b id="pm"></b><strong id="bv"></strong></header>
<video id="v" playsinline preload="auto"></video>
<input type="range" min="0" max="359" value="120" id="bar" aria-label="Cadru">
<section><button id="prev">←</button><button id="play">Redă</button><button id="next">→</button><output id="metrics"></output></section>
<nav><a id="first">PNG la 2 s</a><a id="second">PNG la 5 s</a><a href="capturi.jpg">10 capturi</a><a href="cadre.csv">Date pe cadru</a><a href="timpi.csv">Timpi de randare</a></nav>
<p>Folosește săgețile pentru a trece de la un cadru la altul. Videoclipurile sunt comprimate. Capturile PNG și scorurile provin direct din cadrele RGB originale.</p>
<small>SSIM RGB măsoară similaritatea structurală. 1 înseamnă imagini identice. MAE este diferența absolută medie pe canal, pe scara 0–255. FPS-ul indică mediana a trei rulări fără VSync, cu sincronizare GPU la fiecare cadru și fără captură. Primele 60 de cadre din fiecare rulare sunt excluse din măsurarea vitezei. Motoarele folosesc același flux PCM și analizoare audio proprii.</small>
<script>
const data=DATASET;
const $=id=>document.getElementById(id), v=$('v'),sel=$('sel'),bar=$('bar');
data.forEach((r,i)=>sel.add(new Option((i+1)+' · '+r.name,i)));
function show(n){
 n=Math.min(359,Math.max(0,n));bar.value=n;
 let [s,m]=data[sel.value].frames[n];
 $('metrics').textContent='Cadru '+n+' / 359   ·   '+(n/60).toFixed(3)+' s   ·   SSIM '+s.toFixed(4)+'   ·   MAE '+m.toFixed(2);
}
function seek(n){v.pause();show(n);v.currentTime=(Number(bar.value)+0.25)/60}
function load(){
 const i=Number(sel.value),r=data[i];v.pause();v.src=(i+1)+'.mp4';v.onloadedmetadata=()=>seek(120);
 $('pm').textContent='projectM 4.2.0 · OpenGL · '+r.pm+' FPS';
 $('bv').textContent='BelViz · Metal · '+r.bv+' FPS';
 $('summary').textContent='Medii pe 360 de cadre   ·   SSIM '+r.ssim+'   ·   MAE '+r.mae;
 $('first').href=(i+1)+'-120.png';$('second').href=(i+1)+'-300.png';
}
sel.onchange=load;bar.oninput=()=>seek(+bar.value);
$('prev').onclick=()=>seek(+bar.value-1);$('next').onclick=()=>seek(+bar.value+1);
$('play').onclick=()=>v.paused?v.play():v.pause();
v.onplay=()=>$('play').textContent='Pauză';v.onpause=()=>$('play').textContent='Redă';
document.onkeydown=e=>{if(e.key=='ArrowLeft'||e.key=='ArrowRight'){e.preventDefault();seek(+bar.value+(e.key=='ArrowRight'?1:-1))}};
function tick(){if(!v.paused)show(Math.floor(v.currentTime*60));requestAnimationFrame(tick)}
load();tick();
</script></html>'''.replace('DATASET',json.dumps(data)))
