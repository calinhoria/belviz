# BelViz 0.1

Prototip desktop în Rust. Din rădăcina proiectului, cu Rust instalat prin rustup

```sh
source "$HOME/.cargo/env"
cargo run
cargo run -- --audio "/cale/piesa.flac" --preset presets/aurora.belviz
cargo test
cargo run -- --smoke
```

Fără fișier audio, animația folosește un puls sintetic. Space controlează pauza audio, R reîncarcă presetul și Esc închide fereastra. Dacă `--audio` este un dosar, melodiile lui se redau pe rând, iar N trece la următoarea. Modul --smoke se închide după 30 de cadre.

Presetul TOML v1 conține name, version și fragment. Funcția WGSL visualize(uv: vec2f) întoarce culoarea RGB liniară. Coordonatele sunt normalizate cu originea sus în stânga. Sunt disponibile frame.size în pixeli, frame.time în secunde, frame.bass și spectrum(i) pentru indicii 0u–63u. Analiza folosește FFT pe 2048 de eșantioane mono cu fereastră Hann. Folosește doar shadere de încredere. Cu `nation = true`, `spectrum(i)` și `wave(i)` conțin în schimb mișcarea din js.nation (Max Roncace și Nathan Cook, LGPL 2.1): 40 de note joase de la 23 Hz, mărimea emblemei, scuturarea, zborul prafului și cât ies cele opt straturi colorate; detaliile sunt în `src/nation.rs`.

Biblioteca Rust expune Preset::load, Renderer::new și Renderer::draw pentru o textură wgpu furnizată de gazdă. Playerul desktop gestionează fereastra și redarea audio. Android și interfața C sunt planificate. Importul MilkDrop este parțial.

## BelViz în altă aplicație

Motorul nu redă sunet. Aplicația gazdă își redă muzica și trimite eșantioanele; BelViz le analizează și desenează în textura primită. Fără player și fără importul MilkDrop, dependența este:

```toml
belviz = { path = "../belviz", default-features = false }
```

```rust
let mut list = Playlist::open("presets/themes", device.clone(), format, Options::default())?; // dosar sau fișier
let mut sound = Sound::new(48000);
// la fiecare cadru:
sound.push(&pcm, 2); // f32 intercalat; push_i16 pentru i16
list.draw(&device, &queue, &view, [width, height], time, sound.frame(time));
```

`set_track` trimite titlul, artistul și coperta, iar `select` și `go_to` schimbă presetarea, care se încarcă în fundal. Exemplu complet: `cargo run --no-default-features --example host -- presets/themes /tmp/cadru`.

Playerul acceptă și un dosar: `cargo run -- --preset presets/themes`.

## Panouri frontale

`presets/panels` sunt cincizeci și șase de panouri văzute drept din față, pentru un ecran montat într-un amplificator: ace, afișaj fluorescent, osciloscop, tuburi nixie, tablă cu clapete, receiver, casetofon, magnetofon, amplificator auriu, egalizator, steampunk, cyberpunk, radio vechi, mecanism de ceas, sintetizator de buzunar, tonomat, carlingă de avion, pinball, sonar de submarin, sintetizator modular și cinci casetofoane auto: 1960, 1985, 1998, cupru și tuning. Cinci sunt simple, pe fond negru, desenate numai din cod: inel, panglică, puncte, capsule și ceas. Două sunt tehnologie extraterestră: o navă vie și un monolit cu inele de semne. Unul e plin de cod verde care cade, iar altul e un afișaj cu LED-uri rotunde. Unul e o suprafață întunecată spartă în cioburi, cu lumină colorată prin crăpături: pornește din negru și se sparge altfel la fiecare piesă. Altul e un fagure auriu, cu o lumină care se plimbă pe sub el. Altele trei: o eclipsă a cărei coroană e spectrul, bordul unei mașini de curse și zece plăci de sticlă gravată, luminate de jos. Cinci sunt aparate de muzică: un pick-up al cărui șanț se aprinde sub ac, un amplificator cu opt lămpi, o mașină de ritm care notează toba, premierul și cinelele, un CD player și un mixer de DJ. Zece sunt făcute din coperta piesei și din culorile ei: rânduri de pictură trase de muzică, coloane de culoare, fâșii care se despart, puncte, inele, titlul decupat din copertă, un relief din linii, coperta oglindită în apă, un mozaic de forme geometrice și pătrate care se răsucesc. Două sunt de sărbători: Crăciun, cu brazi și beculețe, și Anul Nou, cu artificii. Fiecare arată piesa, progresul și starea redare/pauză. Un preset poate citi `song_playing` (1 cât timp cântă), `level_left` și `level_right` (nivelul fiecărui canal) și `wave_start` (de unde se citește `wave()` ca forma de undă să stea pe loc). La un text cu `scroll_step`, `scroll_loop = "  ***  "` îl face să se rotească literă cu literă, fără pauză.

## Petrecere: pentru proiector pe perete

`presets/party` are teme pentru un proiector într-o cameră întunecată: `living-wall` (peretele se rupe în blocuri care ies spre cameră), `hyper-tunnel` (zbor printr-un tunel de lumină), `mandala` (un caleidoscop desenat de sunet), `dragon-eye` (un ochi uriaș care se uită prin cameră) și `neon-dancers` (cinci oameni de neon, o mișcare nouă la fiecare bătaie). Negrul nu dă lumină, deci marginile imaginii nu se văd. Culorile se schimbă la 32 de bătăi, iar forma peretelui, a tunelului și a mandalei la 16. `disco-1977` deschide peretele într-o discotecă din New York: podeaua luminoasă, becurile de pe arcade, globul cu oglinzi și boxele urmează muzica; marginea de jos a imaginii se pune la nivelul podelei. `arcade-1985` îl deschide într-o sală de jocuri cu neoane: apusul e făcut din spectru, grila de pe podea vine spre cameră, inelele palmierilor sunt indicatoare de nivel, iar pe ecrane rulează mici jocuri. `rave-1992` îl deschide într-un depozit cu lasere verzi, lumini mobile prin fum, semne care strălucesc în ultraviolet și turnuri de boxe. `psychedelic-1967` îl deschide într-o sală de concerte cu proiecții de ulei și cerneală pe pereți, arcade care își trec culorile de la una la alta și o scenă care așteaptă trupa. `gatsby-1925` îl deschide într-o sală de bal: candelabrul de cristal, coloanele aurii, turnurile de șampanie și evantaiul de raze din spatele scenei urmează muzica, iar prin aer cad hârtiuțe aurii. `las-vegas` îl deschide spre promenada de lângă lac din Las Vegas, pregătită de petrecere: fântânile dansează pe muzică în fața luminilor orașului. `ibiza` îl deschide spre o terasă de lemn pe plaja din Ibiza, la apus: arcadele, palmierii și piscinele își schimbă culorile odată cu muzica, soarele respiră cu basul, iar prin aer zboară petale de bougainvillea. `rio` îl deschide spre o terasă la golful din Rio de Janeiro: artificiile se sparg pe bătaie deasupra Căpățânii de Zahăr, tobele răspund, iar lumina curge pe valurile din pavajul Copacabana. `tokyo` îl deschide spre marea intersecție din Tokyo: ecranele de pe clădiri cântă piesa, felinarele roșii și dungile trecerii sunt notele ei, iar totul se oglindește în piatra udă, printre petale de cireș. `full-moon` îl deschide spre plaja petrecerii Full Moon din Thailanda: cercurile de foc și torțele ard după bas, luna își lasă drumul pe golf, iar pânzele și plăcile de surf pictate strălucesc în întuneric. `untold` îl deschide spre scena mare de pe stadionul din Cluj: ochii lupului ard cu basul, luna din spatele lui bate odată cu el, lumina aleargă prin rădăcini pe bătaie, iar focul, scânteile și laserele se oglindesc în podeaua lucioasă. `tomorrowland` îl deschide spre o scenă de basm pe malul unui lac: cartea uriașă scrie pe muzică și aruncă raze aurii, fluturii bat din aripi pe bas, roțile dințate se mișcă pe bătaie, iar fiecare vitraliu, cascadele și șirul de fântâni își iau lumina din notele piesei. `coachella` îl deschide spre festivalul din deșert, la apus: palmierii își trec lumina de la unul la altul, roata mare se învârte și e un ecran rotund, sute de drone desenează pe cer, turnul curcubeu și globurile cu oglinzi urmează muzica, iar reflectoarele desenează pe iarbă. `burning-man` îl deschide spre orașul de artă din deșert, noaptea: caracatița de cupru aruncă foc pe bătaie, Omul de neon se umple cu notele piesei și ia foc când revine basul, vârtejuri de flăcări dansează lângă el, iar pânzele corăbiei sunt ecrane. `glastonbury` îl deschide spre o fermă englezească, la apus: scena-piramidă e pictată cu lumină, steagurile flutură pe bas, fiecare piatră din cercul de pietre e o notă, păianjenul de metal suflă foc, în părțile liniștite burnițează peste bălți, iar când revine basul cerul se umple de stele. `oktoberfest` îl deschide spre un cort de bere din München, înainte să vină oamenii: tuba, toba, trombonul și acordeonul cântă singure și aruncă note în aer, berea sare din halbe pe bătaie, becurile aleargă pe coroanele de hamei, iar când revine basul tot peretele se umple cu bere și spumă. Se dau una după alta cu:

```sh
cargo run --release -- --audio "/cale/dosar" --preset presets/party --auto --interval 90
```

## Scene cu program propriu

`[scene]` dă presetului propriul program WGSL, cu buffere, texturi și treceri de calcul sau desen, rulate în ordine înaintea fundalului. Funcția `visualize` citește texturile făcute de ele. Exemple complete, pentru plăci video rapide: `presets/scenes/fountain.belviz`, o fântână cu 40 de jeturi, și `presets/scenes/discoball.belviz`, un glob cu oglinzi, lasere și fum, și `presets/scenes/paintorb.belviz`, o sferă de vopsea în apă din care iese forma de undă. Alte cinci: `liquidmetal` (metal lichid), `plasmaglobe` (glob cu plasmă), `teslacoils` (bobine Tesla), `oldradio` (un radio vechi) și `hifi` (receiver, amplificator și pick-up). A noua, `marbles`, e o mașină cu bile. Ultimele două: `highway` (un drum prin oraș, noaptea, pe ploaie, cu turnuri care sunt spectrul) și `ink` (picături de cerneală care cad în apă pe ritm). Doar fântâna, radioul și stația hi-fi folosesc imagini.

```sh
cargo run --release -- --audio "/cale/piesa.flac" --preset presets/scenes/fountain.belviz
```

- `[[scene.buffer]]`: `name` și `size` în octeți; la început conține zerouri.
- `[[scene.texture]]`: `name` și una dintre `source` (imagine), `size = [l, î]` sau `scale` (fracție din ecran). `depth` lângă `size` face o textură 3D, scrisă de treceri de calcul prin `x_next`. `format` este implicit rgba16float. Cu `keep = true`, `x` este imaginea precedentă, iar `x_next` cea scrisă de o trecere de calcul.
- `[[scene.pass]]`: `compute` și `groups`, sau `fragment`, `target` și opțional `vertex`, `vertices`, `instances`, `blend` (`add`, `over`) și `load`. `repeat` repetă trecerea, iar cu `once = true` rulează doar la prima imagine.
- Variabilele din `@group(1)` se leagă după nume. `linear` și `tiled` sunt samplere; `b_read` este bufferul `b` citit într-un vertex shader. `frame.motion.x` este timpul de la cadrul precedent.
- Nu se poate combina cu `coarse` sau `[feedback]`.

## Urme animate pe GPU

Adaugă secțiunea următoare după șirul fragment. Apasă R după salvare. Fără secțiune, motorul desenează direct, fără texturi de istoric.

```toml
[feedback]
decay = 0.964
zoom = 0.52
rotation = 0.38
warp = 0.085
bass_response = 1.25
```

- `decay` este fracția de lumină păstrată la fiecare 1/60 s, între 0 și 1. La 0 urmele dispar, la 1 persistă.
- `zoom` controlează scara prin exp(zoom × secunde). Valorile pozitive extind urmele, cele negative le contractă.
- `rotation` este viteza în radiani pe secundă, pozitivă în sens orar.
- `warp` controlează deformarea sinusoidală în unități de înălțime a imaginii pe secundă.
- `bass_response` multiplică cele trei viteze prin 1 + bass_response × frame.bass. În afară de decay, valorile sunt opționale și implicit zero.

Transformările se aplică numai urmelor. Motorul combină maximul fiecărui canal RGB din cadrul nou și istoricul atenuat. Două texturi RGBA16Float alternează la rezoluția ferestrei. Redimensionarea și reîncărcarea resetează istoricul. Renderer::draw necesită acum acces mutabil.

Test de pixeli pe GPU cu `cargo test --lib -- --ignored`.

Titlul ferestrei arată media FPS calculată din cadrele prezentate, actualizată la aproximativ o jumătate de secundă.
Contorul FPS apare și în colțul din stânga sus după prima măsurătoare. Tasta F ascunde sau afișează contorul din imagine, fără a modifica titlul sau urmele de feedback.

## Formule în presetări

Fiecare câmp din [feedback] acceptă un număr sau o formulă între ghilimele. Exemplu pentru înlocuirea blocului de mai sus

```toml
[feedback]
decay = "0.95 + 0.035 * bass"
zoom = "0.35 + 0.65 * bass"
rotation = "0.48 * sin(time * 0.42) + 0.2 * mid"
warp = "0.055 + 0.12 * treble"
bass_response = 0.4
```

- `time` și `dt` sunt în secunde. La primul cadru dt este zero, apoi este limitat la 0,1 s.
- `bass`, `mid` și `treble` sunt maximele benzilor 0–15, 16–43 și 44–63. `spectrum(i)` folosește un index întreg limitat la 0–63.
- Sunt disponibile `pi`, paranteze, +, -, *, /, sin, cos, abs, sqrt, min, max, pow, lerp(a,b,t) și clamp(x,min,max). Unghiurile sunt în radiani.
- Formulele pot citi starea persistentă definită în [script]. CPU evaluează instrucțiunile o dată pe cadru și transmite rezultatele shaderului. Limite per formulă de 1024 de octeți și 128 de instrucțiuni.
- La reîncărcare cu R, erorile de sintaxă apar în terminal și presetul precedent rămâne activ. Un calcul nefinit produce zero pentru formula respectivă. Rezultatele se limitează la [0,1] pentru decay și [-100,100] pentru ceilalți parametri.

## Variabile persistente și evenimente

Secțiunea opțională `[script]` se adaugă după șirul fragment. Exemplu complet de script și feedback

```toml
[script]
init = "pulse = 0; hits = 0"
beat = "pulse = 1; hits = hits + 1"
frame = "pulse = pulse * pow(0.02, dt)"

[feedback]
decay = 0.96
zoom = "0.3 + pulse"
rotation = "0.4 * cos(hits * pi)"
```

1. La primul cadru, init declară până la 256 de variabile. Expresiile pot citi variabile declarate anterior.
2. La un accent detectat, beat rulează înainte de frame. Detectorul urmărește creșterile spectrului cu un prag adaptiv și minimum 180 ms între impulsuri. Primul cadru stabilește referința. Detectorul nu estimează BPM.
3. La fiecare cadru, inclusiv primul, frame actualizează starea. Variabilele interne beat (0 sau 1) și frame (index de la 0) sunt disponibile în formule. Instrucțiunile se execută în ordine, separate prin punct și virgulă sau linie nouă, maximum 64 pe secțiune. Ora locală este în `time_of_day` (secunde de la miezul nopții), `weekday` (0 este duminica) și `month_day` (1–31).
4. Formulele de feedback citesc starea actualizată. În WGSL, state(0u) citește prima variabilă declarată, state(1u) pe a doua și așa mai departe.

Starea aparține fiecărei instanțe Renderer. Redimensionarea păstrează variabilele. Reîncărcarea reușită cu R le reinițializează. În modul demonstrativ, un impuls sintetic apare la fiecare jumătate de secundă.

## Osciloscoape și spectru

Rulează `cargo run -- --preset presets/signal.belviz` pentru toate cele trei moduri. Adaugă `--audio "/cale/piesa.flac"` pentru muzică. Fără fișier, playerul generează o undă și benzi sintetice.

Un preset acceptă până la opt blocuri `[[waveform]]`, desenate în ordine peste fragment. Dacă feedback este activ, formele lasă urme. Parametrii numerici acceptă și formule cu variabile din script.

| Parametru | Semnificație |
|---|---|
| type | linear pentru PCM de la stânga la dreapta, circular pentru PCM în jurul centrului sau spectrum pentru 64 de bare FFT |
| position | [x, y] în coordonate normalizate de la stânga sus. Centrul osciloscopului sau mijlocul bazei spectrului |
| amplitude | Deplasare în fracții din înălțimea imaginii, implicit 0.15 |
| radius, rotation | Pentru cerc, raza în fracții din înălțime și rotația în radiani, implicit 0.25 și 0 |
| width | Lățimea liniei sau spectrului ca fracție din lățimea ferestrei, implicit 0.9 |
| thickness | Grosime în pixeli, implicit 2. Barele sunt limitate la 92% din spațiul fiecărei benzi |
| color, opacity | Culoare sRGB #RRGGBB și opacitate 0–1, implicit alb opac |

Aplicația gazdă trimite ultimul bloc mono prin `Renderer::set_waveform(&pcm)` înainte de draw. Cele 2048 de eșantioane sunt în ordine cronologică, limitate la [-1,1]. În WGSL, `wave(i)` citește PCM (0u–2047u), iar `spectrum(i)` citește FFT (0u–63u).

## Forme geometrice

Rulează `cargo run -- --preset presets/prism.belviz`. Prism combină două triunghiuri, un hexagon, două cercuri și un osciloscop circular. Pentru muzică adaugă `--audio "/cale/piesa.flac"`.

```toml
[[shape]]
type = "polygon"
sides = 6
position = [0.5, 0.5]
radius = "0.24 + 0.08*bass"
rotation = "time*0.4"
color = ["0.1+bass", "0.2+mid", "0.4+treble"]
opacity = 0.35
outline_color = "#9AFFFF"
outline_width = "2+4*bass"
outline_opacity = 0.9
```

- Până la 32 de blocuri `[[shape]]` se desenează în ordinea declarată, peste fragment și sub formele de undă. Feedbackul include formele.
- `type = "circle"` desenează un cerc. Pentru `"polygon"`, sides este un întreg fix între 3 și 128, implicit 6.
- Poziția implicită este centrul [0.5, 0.5], cu originea sus în stânga. Raza este o fracție din înălțime (implicit 0.2), măsurată până la vârfuri. Primul vârf pornește în sus, rotația pozitivă este orară în radiani.
- Umplerea și conturul acceptă culori sRGB #RRGGBB sau trei canale RGB liniare între 0 și 1. Ambele sunt implicit albe. Canalele, poziția, raza, rotația, opacitățile și grosimea acceptă expresii și variabile persistente.
- Opacitățile sunt independente, implicit 1. Grosimea conturului este în pixeli, implicit 0. Pentru un inel folosește un cerc cu opacity = 0 și outline_width pozitiv.

- Corpuri 3D: `type = "sphere"`, `"cube"`, `"prism"` sau `"pyramid"` (`sides` între 3 și 12, implicit 3 la prismă și 4 la piramidă). `rotation` le rotește pe ecran, `tilt` le înclină spre privitor (implicit 0.45), iar `spin` le învârte în jurul axei lor (implicit 0.6), toate în radiani; de exemplu `spin = "time*0.5"`. Sunt luminate automat, `outline_width` le desenează muchiile, iar materialele `glass`, `metal`, `wood`, `charcoal` și `water` le urmează fețele.

## Particule GPU

Rulează `cargo run -- --preset presets/embers.belviz` pentru două emițătoare, explozii și dâre luminoase. Adaugă `--audio "/cale/piesa.flac"` pentru sincronizare cu muzica.

```toml
[[particles]]
count = 2048
position = [0.5, 0.5]
rate = 40
burst = "120 + 180*bass"
speed = "0.35 + bass*0.4"
direction = 0
spread = "2*pi"
gravity = 0.32
turbulence = "0.2 + treble"
lifetime = 1.6
size = 2
trail = 0.065
brightness = 0.5
color = "#FFF3BB"
end_color = "#FF2244"
```

- Până la 8 emițătoare. Fiecare are o capacitate fixă count între 1 și 65536. La umplere sunt înlocuite particulele cele mai vechi. Ceilalți parametri numerici acceptă expresii.
- rate controlează emisia continuă în particule pe secundă. burst adaugă particule la fiecare impuls detectat de același detector ca script.beat. Pentru explozii izolate setează rate la 0.
- position folosește coordonate normalizate. direction este în radiani, de sus în sens orar, spread este deschiderea conului. speed este viteza maximă inițială în înălțimi de ecran pe secundă. Viteza și durata de viață în secunde (lifetime) variază ușor între particule.
- gravity este accelerația verticală în înălțimi de ecran pe secundă la pătrat, pozitivă în jos. turbulence controlează accelerația oscilantă.
- size controlează raza în pixeli, brightness intensitatea. Culorile hexazecimale se interpolează cu vârsta. trail extinde lumina în spatele particulei pe direcția vitezei, între 0 și 0,5 s. Feedbackul opțional păstrează traseul curbat al cadrelor anterioare.
- Pentru artificii: drag este frecarea cu aerul (pe secundă), ball = 1 aruncă scânteile ca o sferă văzută din lateral, twinkle le face să pâlpâie spre final, iar hue (0–1) rotește culorile și se păstrează de la lansarea particulei. Implicit toate sunt 0.
- Simularea necesită compute shaders. Pozițiile și vitezele rămân pe GPU. Particulele se desenează aditiv deasupra formelor geometrice și sub osciloscoape. Presetările fără particule nu alocă aceste buffere.

## Postprocesare GPU

Rulează `cargo run -- --preset presets/embers.belviz`. Secțiunea opțională `[post]` se aplică imaginii complete, înainte de contorul FPS. Istoricul de feedback conține scena originală. Parametrii acceptă și formule cu variabile persistente.

```toml
[post]
bloom = "0.55 + 0.4*bass"
bloom_threshold = 0.35
bloom_radius = 9
blur = "0.8 + 0.6*treble"
chromatic_aberration = "1.2 + 3*beat"
vignette = 0.46
exposure = -0.25
contrast = 1.02
saturation = 1.14
gamma = 1.04
gain = [1.04, 1, 0.98]
```

- **Bloom** adaugă un halou în jurul zonelor luminoase. Intensitatea implicită este 0. Pragul implicit este 0.65 în RGB liniar, măsurat pe canalul cel mai luminos. Raza implicită este 8 pixeli. Filtrul rulează la jumătate din rezoluție pe fiecare axă.
- **Blur** aplică un filtru gaussian orizontal și vertical la rezoluție completă. Raza se exprimă în pixeli. La valoarea 0 se omit trecerile de blur. Același principiu se aplică separat pentru intensitatea bloom.
- **Chromatic aberration** deplasează radial roșul și albastrul în sensuri opuse. Valoarea este deplasarea în pixeli la mijlocul marginii. O valoare negativă inversează sensul.
- **Vignette** întunecă marginile între 0 și 1. **Exposure** este în trepte EV (+1 dublează lumina).
- **Gain** multiplică separat canalele RGB liniare. **Saturation** la 0 produce tonuri de gri. **Contrast** folosește un punct fix de 0.18. **Gamma** aplică puterea 1/gamma înainte de conversia în formatul suprafeței. Valorile neutre sunt 1 pentru acești patru parametri.
- Fără [post] nu se alocă texturile intermediare. Cu [post], acestea ocupă aproximativ 40 MiB la 1920×1080, separat de istoricul de feedback.

## Redare automată

```sh
cargo run -- --auto --interval 20 --beat-sync
cargo run -- --preset presets/prism.belviz --audio "/cale/piesa.flac" --auto --interval 30 --beat-sync
```

Playerul citește la pornire lista de fișiere `.belviz` și `.milk` din directorul presetului inițial. Folosește un director cu presetări de încredere. Ordinea este alfabetică și ciclică. Următorul preset se compilează în fundal. Erorile apar în terminal și fișierele invalide sunt sărite. Dacă nu există alternative valide, presetul curent continuă.

| Opțiune | Efect |
|---|---|
| `--auto` | Activează schimbarea automată. Implicit se păstrează presetul inițial. |
| `--interval 30` | Secunde cât rămâne o presetare, implicit 30. |
| `--beat-sync` | Schimbă presetarea la primul accent detectat după termen și după încărcare. Dacă nu apare un accent, așteaptă cel mult 2 secunde după termen. |

Săgețile stânga/dreapta selectează presetul anterior/următor. A comută modul automat și B sincronizarea cu beat-ul. R reîncarcă presetul curent. Modul automat folosește timpul real și continuă dacă sunetul este pus pe pauză.

Presetarea următoare se încarcă în fundal, apoi o înlocuiește direct pe cea de pe ecran. Opțiunea `--smoke-frames 200` oprește playerul după 200 de cadre pentru testare.

## Text, fonturi, imagini și metadate

Rulează `cargo run -- --preset presets/now-playing.belviz --audio "/cale/piesa.mp3"`. Fără muzică, presetul afișează un exemplu cu osciloscop. Playerul citește etichetele audio și preferă coperta frontală. În absența titlului folosește numele fișierului fără extensie.

```toml
[[image]]
source = "${track.cover}"
position = [0.5, 0.36]
size = 0.38
scale = "1 + 0.035*bass"
opacity = 0.95

[[text]]
value = "${track.artist} — ${track.title}"
font = "bold"
position = [0.5, 0.7]
size = "32 + 3*beat"
color = "#ACFFEC"
max_width = 0.85
```

- Până la 32 de blocuri în total. Imaginile se desenează înaintea textelor, după postprocesare. Nu lasă urme de feedback.
- `source` acceptă o cale PNG, JPEG sau WebP ori `${track.cover}`. Pentru copertă, `fallback = "default.png"` indică o imagine alternativă. În lipsa ambelor, stratul rămâne ascuns.
- `font` acceptă sans (implicit), bold sau o cale către un font TTF/OTF compatibil cu fontdue. Fonturile implicite depind de sistem. Căile relative pornesc din directorul presetului. Pentru portabilitate, distribuie un font licențiat împreună cu presetul. Textul este rasterizat pe CPU la schimbare, apoi compus pe GPU. Limita este de 512 caractere pe bloc. Nu există modelare tipografică avansată pentru scrieri complexe.
- În value folosește `${track.title}`, `${track.artist}`, `${track.album}`, `${track.genre}`, `${track.year}`, `${track.number}`, `${track.duration}` și `${track.position}`. Durata și poziția au formatul minute:secunde. Câmpurile lipsă devin șiruri goale. Textul fallback se aplică dacă întregul rezultat e gol.
- position indică centrul normalizat. size este în pixeli pentru font și în fracții din înălțimea ferestrei pentru imagine. max_width limitează lățimea ca fracție din fereastră, păstrând proporțiile. Pentru imagini, aspect (lățime/înălțime) decupează din centru: `aspect = 1` dă un pătrat, iar corner_radius (0–1) rotunjește colțurile. Aceste valori, scale, rotation (radiani) și opacity acceptă expresii. color este o nuanță multiplicativă #RRGGBB.
- Aplicația gazdă poate construi `belviz::Track` sau folosi `Track::from_file`. Pentru o copertă în memorie, folosește `track.set_cover(bytes)?`. Apelează `renderer.set_track(&track)` la schimbarea piesei și `renderer.set_track_position(secunde)` la actualizarea poziției.

### Ecran „Now Playing” cu zăpadă

`cargo run -- --preset presets/now-playing-snow.belviz --audio "/cale/piesa.mp3"`

Coperta și textele (artist, titlu) sunt desenate de stratul media, iar un shader `[foreground]` le îngheață și le acoperă cu zăpadă. Fulgii stratului din mijloc sunt particule deterministe (poziție = funcție de bandă și timp). Când un fulg atinge coperta, o literă sau zăpada deja depusă, dispare și amprenta lui devine zăpadă exact în acel punct. Depunerea este permanentă: se păstrează în starea stratului și dispare doar la schimbarea piesei sau redimensionarea ferestrei. Se adună doar pe margini orizontale (sus pe copertă și pe litere), plus fulgi izolați rari, deci textul rămâne lizibil.

- `fn foreground(uv) -> vec4f` scrie starea persistentă (aici: r = înălțimea depunerii, g = fulgi, b = ștampilă de timp). `fg_prev(uv)` citește starea cadrului anterior, iar `fg_media(uv)` masca alfa a coperții și a textelor.
- `fn foreground_present(state: vec4f, uv: vec2f) -> vec4f` este opțională. Dacă există, transformă starea în imaginea afișată (aici: sticlă înghețată pe copertă și litere, zăpada depusă și fulgii care cad). Fără ea se afișează direct starea.
- La `[[text]]`, `reference_height = 1080` face ca `size` (în pixeli) să scaleze cu înălțimea ferestrei.
- La `[[text]]`, `lines = 2` împarte un text lung, între cuvinte, în cel mult două rânduri de lungime apropiată (1–6). `line_height = 0.7` apropie rândurile (implicit 1).
- La `[[text]]`, `size` este mărimea maximă, iar `min_size` cea minimă, în aceeași unitate. Un text mai lung decât `max_width` se micșorează până la `min_size` (implicit 50% din `size`). Dacă tot nu încape, se derulează spre stânga, reapare după un spațiu, stă 5 secunde și pornește din nou. Pentru afișajele cu caractere de lățime fixă, `scroll_step` stabilește pasul în em. Cu fonturile BelVizLCD și BelVizLED, `scroll_step = 0.6` mută textul cu un caracter la fiecare 0,28 secunde. `scroll = false` oprește derularea.
- Layout-ul presupune coperta deasupra și textul sub `SPLIT_Y` (0.575). Dacă muți elementele, ajustează acea constantă.

### Ecran „Now Playing” în flăcări

`cargo run -- --preset presets/now-playing-fire.belviz --audio "/cale/piesa.mp3"`

Folosește de trei ori efectul integrat `fire`: o dată ca fundal, o dată aplicat pe copertă și o dată pe titlu și artist, fiecare cu setările lui. Imaginea și textul rămân lizibile. Presetul conține doar așezarea în pagină și câteva rânduri de parametri.

### Presetări tematice

`cargo run -- --preset presets/themes/vinyl.belviz --audio "/cale/piesa.mp3"`

Treizeci și opt de scene „Now Playing” în `presets/themes`, gândite pentru 16:9. Coperta, titlul și artistul vin din piesă. Boombox-urile, scenele de pe insulă și cele cu graffiti nu folosesc coperta. Imaginile și fontul fiecăreia sunt în directorul cu același nume; fonturile sunt sub licența OFL, inclusă lângă ele.

| Preset | Scena | Ce urmează muzica |
|---|---|---|
| vinyl | Pick-up văzut de sus, coperta pe disc | Inelul de spectru, lumina pe disc |
| cabin | Cabană de munte în zăpadă, fără bare de spectru | Aurora boreală și beculețele, fiecare pe altă frecvență; fumul și ferestrele pe bas |
| boombox-street | Boombox pe stradă, titlul ca graffiti pe zid | Difuzoarele, acele, spectrul pe segmente de pe afișaj, praful și foile |
| boombox-neon | Panoul unui boombox cu neon, titlul pe casetă și pe afișaj | Inelele de neon, nouă glisoare pe nouă frecvențe, acele |
| boombox-pop | Boombox de jucărie în stil Memphis | Săriturile pe ritm, fața de pe afișaj, fiecare formă pe altă frecvență |
| island-cocktail | Bar pe plajă la apus, titlul ca firmă de neon | Suprafața băuturii este sunetul; șase pahare mici se umplu pe șase frecvențe |
| island-crab | Crab DJ pe plajă, artistul pe pupitru | Crabul și cleștele, discurile, scoicile-difuzor, cinci crabi pustnici pe cinci frecvențe |
| graffiti-monster | Monstru pictat care iese din zid, titlul cu litere balon | Gura și unda de vopsea pe care o strigă, cinci personaje pe cinci frecvențe |
| graffiti-stencil | Perete cu șabloane în ploaie, alb, negru și roșu | Cablul care desenează sunetul cu șase păsări pe el, fata care dă din cap, inima, lampa |
| room-hifi | Camera unui adolescent din anii 80, coperta lângă pick-up, titlul pe afișajul receiverului | Difuzoarele, acele, egalizatorul, lampa cu lavă |
| room-tvs | Perete de televizoare vechi, coperta pe cel mai mare | Douăsprezece ecrane, fiecare cu altă parte din sunet |
| player-classic | Player clasic din anii 90, desenat pixel cu pixel | Spectrul și zece glisoare pe zece frecvențe; ceasul arată poziția în piesă |
| player-llama | O lamă care dansează pe player | Pașii lamei pe ritm, spectrul din spate, glisoarele |
| christmas-room | Camera de Crăciun din primul vizualizator BeeSonic, coperta în ramă, titlul gravat pe placa de alamă | Luminițele din brad și ghirlandă, pas cu pas pe ritm, în șase feluri; focul pe bas |
| park-night | Parc de distracții noaptea: roată mare și montagne russe, coperta pe cer | Becurile de pe spițe sunt spectrul, câte un foc de artificii la fiecare bătaie, trenul trece pe șină |
| clock-shelves | Raft cu 35 de ceasuri de toate felurile, fără copertă; toate arată ora reală | Cutiile se aprind pe coloane ca un spectru, ceasurile sar sau se leagănă la fiecare bătaie |
| rack-silver | Rack hi-fi argintiu din anii ’70, fără copertă; titlul pe afișajul cu puncte | Patru VU-metre cu ac, benzi de magnetofon care se rotesc, egalizator și spectru din puncte |
| rack-black | Turn hi-fi negru din anii ’80, fără copertă; piesa și timpul scurs pe CD player, ora reală pe timer | Analizor de spectru, indicatoare de vârf, egalizator, ace, CD și casete care se rotesc |
| bar-cabinet | Dulap de bar din mahon cu 20 de sticle și o halbă de bere, fără copertă; titlul cu litere aurii pe o placă | Lumina urcă în fiecare sticlă ca un spectru, berea crește cu basul, spuma tresare la bătăi |
| train-autumn | Compartiment de tren toamna, fără copertă; dealuri, sat și tufișuri trec pe la fereastră, titlul cu litere de alamă sub masă | Firele de telegraf vibrează cu muzica, fiecare cu altă parte din sunet; lămpile și legănatul vagonului urmează basul |
| train-winter | Vagon de noapte iarna, fără copertă; munți, brazi și ninsoare la fereastră, titlul pe un banner tricotat | Ferestrele caselor se aprind ca un spectru, lămpile urmează basul |
| rig-cyber | Boombox cyberpunk blindat, în ploaie, fără copertă; titlul și artistul pe un ecran cu puncte | Spectru în spatele sticlei crăpate, membranele și inelele portocalii urmează basul, ventilatoare, ac, nivel stânga/dreapta |
| rig-steam | Pick-up steampunk din alamă și mahon, fără copertă; titlul pe o placă de email, ora reală în patru tuburi | Osciloscop rotund, tuburile de orgă sunt spectrul, manometre, egalizator, roți dințate, abur |
| lab-scope | Aparat de laborator cu două ecrane, fără copertă; titlul pe afișajul din mijloc | Osciloscop cu canalele stâng și drept, analizor de spectru cu 128 de bare și vârfuri reținute |
| party-disco | Petrecere în camera fetei: o fată și o pisică din desene animate dansează, coperta în rama de pe perete | Plăcile podelei sunt spectrul, cei doi își schimbă poziția la bătăi, globul cu oglinzi, confetti |
| party-dj | Pisica DJ la pick-up, coperta în rama de pe perete, titlul pe o casetă luminoasă | Creioanele cerate sunt spectrul, becurile oglinzii urmează notele, pisica dă din cap cu basul și mișcă discul la bătăi |
| party-zumba | Mama și fiica la zumba în fața televizorului, fără copertă; titlul pe ecranul televizorului | Schimbă pozițiile de dans la bătăi, spectrul e pe televizor, becurile urmează notele, focul arde și pisica dă din cap |
| christmas-wheel | Târg de Crăciun modern cu roată mare, fără copertă; titlul pe panoul cu LED-uri | Liniile de lumină ale roții sunt spectrul, roata se învârte, cabinele atârnă drept, lumina se vede pe pavajul ud, ninge |
| disco-club | Club disco cu pupitru de DJ, fără copertă; titlul pe firma cu becuri | Pereții de lămpi și pupitrul sunt spectrul, podeaua își schimbă culorile la bătăi, globul cu oglinzi se învârte, reflectoarele se leagănă, difuzoarele se mișcă cu basul |
| keys-analog | Sintetizator analogic în lumina soarelui, fără copertă; titlul pe afișajul de chihlimbar | Cursoarele luminoase sunt spectrul, ecranul desenează sunetul, clapele se apasă după note |
| keys-home | Orgă de jucărie pe covor, fără copertă; titlul pe ecranul LCD | Difuzoarele se mișcă cu basul, omulețul cântă la bătăi, spectru pe ecran, tobele și becurile numără |
| decks-disco | Consolă disco din lemn cu două pick-up-uri, fără copertă; titlul pe afișajul de chihlimbar | Lămpile colorate sunt spectrul, două ace VU, discurile se învârt, lumini de la globul cu oglinzi |
| decks-pads | Controler DJ cu 32 de pătrate luminoase, fără copertă; titlul și timpul pe ecran | Fiecare pătrat e o notă, inelele și indicatoarele arată nivelul, forma de undă pe două canale și spectru |
| proto-slim | Aparat muzical subțire din aluminiu, fără copertă; titlul pe ecranul negru | Liniile colorate sunt spectrul, rolele se învârt, tastele se aprind după note, lămpile numără bătăile |
| proto-board | Prototip cu plăci electronice, fără copertă; titlul pe afișajul LCD | Trei omuleți din pixeli dansează pe bătăi, barele sunt spectrul, butoanele se aprind, difuzorul se mișcă cu basul |
| proto-modular | Aparat din module colorate, fără copertă; titlul pe ecranul negru | Ecranul rotund desenează sunetul, punctele luminoase sunt spectrul, lămpile numără bătăile, tastele se aprind după note |
| proto-tape | Magnetofon alb cu șase canale, fără copertă; titlul pe afișajul LCD | Rolele se învârt, cele șase indicatoare arată sunetul de la grav la acut, cursoarele și butoanele îl urmează lent |
| teen-desk-80s | Biroul unui adolescent din anii ’80, fără copertă; titlul pe monitorul verde | Monitorul desenează sunetul, cele șapte becuri sunt spectrul, lampa și difuzoarele urmează basul, camera trece de la lumina lunii la lumină caldă |
| dj-console | Pupitru de DJ din anii ’70, albastru cu cupru, fără copertă; titlul pe afișajul de sus | Inelele din jurul discurilor sunt spectrul, acele urmează intensitatea, brațele înaintează cu piesa, becurile de sus sar la bătăi; în liniște discurile se opresc |
| santa-factory | Fabrica lui Moș Crăciun cu mașina de jucării, fără copertă; titlul pe panoul mare din lemn | Cele douăsprezece becuri sunt spectrul, acul și viteza benzii urmează intensitatea, roțile dințate se învârt, jucăriile sar la bătăi, presele și focul urmează basul, coșurile scot fum la fiecare bătaie |
| bee-nation | Plajă la apus cu emblema Bee Nation în mijloc, fără copertă; titlul jos | Forma albă sare cu notele joase, culorile o urmează cu o clipă mai târziu, praful alb zboară din mijloc mai repede la bas |
| waterfall-paper | Cascadă japoneză din hârtie decupată, fără copertă; titlul pe soarele roșu | Fâșiile de hârtie sunt spectrul, două panglici unduiesc cu sunetul, crapul sare la bătăi, valurile și cocorul se leagănă, frunze de arțar cad |
| waterfall-temple | Templu în junglă cu difuzoare uriașe de piatră printre cascade, fără copertă; titlul cu litere aurii pe piatră | Difuzorul mare urmează basul, celelalte note mai înalte, lumina de chihlimbar crește în ele, stropi și cercuri pe apă la bătăi |
| nostalgia-radio | Radio vechi cu lămpi pe bufetul bunicii, cu peștele de sticlă, fără copertă; titlul pe scala luminată | Peștele strălucește după note, ochiul magic se închide cu volumul, liniuțele scalei sunt spectrul, veioza urmează basul |
| nostalgia-jukebox | Tonomat din anii ’50 într-un restaurant, noaptea, pe ploaie, fără copertă; titlul pe panoul luminat | Lumina urcă în tuburile cu bule, butoanele sunt spectrul, grila urmează basul, discul se învârte |
| nostalgia-arcade | Sală de jocuri din anii ’80, fără copertă; titlul pe panoul aparatului | Rândurile de extratereștri sunt spectrul, nava trage la fiecare bătaie, fiecare buton e o notă |
| nostalgia-desk | Biroul unui adolescent din anii ’90, fără copertă; titlul într-o fereastră veche pe monitor | Undele de pe monitor sunt sunetul, modemul arată volumul, boxele se mișcă cu basul, lampa cu lavă curge, animăluțul virtual sare la bătăi |
| nostalgia-toys | Cufăr cu jucării vechi în pod, fără copertă; titlul pe capac | Ursul bate toba la bătăi, clovnul sare, robotul se leagănă, caii se învârt, bilele de sticlă sunt spectrul |
| rooftop-cats | Cinci pisici cântă pe un acoperiș sub lună, fără copertă; titlul pe zid | Pisicile au încheieturi și dansează pe ritm, toboșarul lovește cinelele la bătăi, ferestrele orașului sunt spectrul, luna urmează basul |
| movie-dinosaur | T-rex pe furtună, văzut din mașină, fără copertă; titlul pe poartă | Dinozaurul respiră și rage, fulgerul cade la fiecare a patra bătaie, bătăile fac cercuri în pahar, lămpile gardului sunt spectrul |
| movie-hyperspace | Cabina unei nave, fără copertă; titlul ca hologramă | Stelele zboară cu viteza basului, butoanele sunt spectrul, ecranele arată spectrul și forma de undă |
| movie-timecar | Mașina timpului pe o stradă ploioasă, fără copertă; titlul pe panoul cinematografului | Fulgerul lovește ceasul la fiecare a patra bătaie, becurile sunt spectrul, focul urmează basul; ceasul arată ora reală |
| movie-wizard | Sala vrăjitorilor, fără copertă; titlul plutește în aer | Lumânările sunt spectrul, fiecare poțiune este o notă, cărțile și bufnița zboară, bagheta scapără la bătăi |
| movie-code | Ploaie de cod peste un oraș noaptea, fără copertă; titlul pe cer | Fiecare coloană de semne este o parte din spectru, din mână pornesc cercuri la bătăi, cabina telefonică urmează basul |
| pro-spectrum | Analizor de spectru, fără copertă și fără imagini; titlul stânga sus | 64 de benzi reale între 20 Hz și 20 kHz, cu vârfuri care cad; podeaua arată ultimele trei secunde |
| pro-waveform | Formă de undă, fără copertă și fără imagini; titlul stânga sus | Unda stă pe loc, în trei fire: bas, medii și înalte; banda de jos arată ultimele secunde |
| studio-analyzer | Analizor de spectru de studio, aparat real pe birou, fără copertă; titlul pe ecranul lui | 64 de benzi reale cu vârfuri ținute, nivelul în dreapta și ultimele trei secunde dedesubt; butoanele bat pe ritm, discul mare urmează tăria |
| studio-oscilloscope | Osciloscop de studio, aparat real pe birou, fără copertă; titlul pe ecranul lui | Unda verde stă pe loc, basul are fasciculul lui portocaliu, iar banda de jos arată ultimele secunde; butoanele bat pe ritm, discul mare urmează tăria |
| beach-bedroom | Dormitor de lux deasupra mării la apus, văzut din pat, fără copertă; titlul pe cer | Lumina aurie de pe mare este spectrul: basul sub soare, înaltele spre dreapta; lumina din tavan bate pe ritm, felinarele urmează înaltele, perdelele și valurile urmează basul |
| italian-village | Piațetă italiană la amurg, fără copertă; titlul pe cer | Jeturile fântânii sunt spectrul, cu basul în mijloc; fiecare fereastră se aprinde pe nota ei, becurile și felinarele urmează ritmul |
| old-pub | Pub vechi cu jocuri: biliard, darts, fotbal de masă, pinball, fără copertă; titlul este firma de neon | Sticlele luminate din spatele barului sunt spectrul, inelul din jurul țintei este al doilea; bilele se rostogolesc, zarurile sar și aparatele de pinball se aprind pe ritm |
| pinball | Masă de pinball văzută de la locul jucătorului, fără copertă; titlul pe panoul luminos | Câmpul de becuri este spectrul, cu basul în mijloc; ritmul aruncă bila cu paletele spre un bumper, becurile aleargă în jurul panoului |
| new-york | Times Square noaptea, după ploaie, fără copertă; titlul pe ecranul din mijloc | Fiecare ecran are alt vizualizator, în altă culoare; asfaltul ud le oglindește, treptele roșii urcă cu basul, farurile taxiurilor clipesc pe ritm |
| london | Malul Tamisei seara, fără copertă; titlul pe cer | Ferestrele palatului sunt spectrul, oglindit în râu, iar roata este al doilea; autobuzul și taxiul trec podul, ceasul din turn arată ora reală |
| paris | Piață cu cafenea și Turnul Eiffel, fără copertă; titlul pe cer | Fântânile sunt spectrul, cu basul în mijloc; lumina turnului urcă odată cu volumul și sclipește pe ritm |

O imagine `[[image]]` cât tot ecranul este fundal: zăpada și ploaia nu se depun pe ea.

## Efecte integrate

Efectele fac parte din bibliotecă și arată bine fără nicio setare:

```toml
[[effect]]
type = "fire"
```

Toți parametrii sunt opționali și acceptă un număr sau o formulă, inclusiv cu variabile din `[script]`:

```toml
[[effect]]
type = "fire"
color = "#2A7BFF"            # flacără albastră
height = "0.4 + 0.3*bass"
sparks = 2
```

- Fără `apply_to`, efectul umple scena, în spatele tuturor componentelor (`layer = "front"` îl mută în fața lor).
- Se pot folosi cel mult 16 efecte, inclusiv același tip de mai multe ori. Se desenează în ordinea din fișier.
- Parametri comuni: `intensity`, `speed`, `scale`, `opacity`, `audio` (cât de mult reacționează la muzică) și `color`.
- `cargo run -- --effects` afișează toate efectele, cu parametrii, valorile implicite și intervalele lor. Un nume greșit sau un număr în afara intervalului produce o eroare clară; rezultatele formulelor sunt limitate la interval.

Cum urmărește un efect muzica:

```toml
audio_source = "treble"      # bass (implicit), mid, treble, full sau range
audio_low = 200              # limitele în Hz, numai pentru range
audio_high = 2000
audio_channel = "left"       # mix (implicit), left sau right
audio = 1.5                  # cât de puternic reacționează
smoothing = 0.2              # 0 urmează fiecare lovitură, 1 se mișcă lent
```

`[[waveform]]` acceptă și el `audio_channel`. Spectrul (`type = "spectrum"` sau `"ring"`, în cerc) are în plus `bars` (2–256), `audio_low`, `audio_high`, `smoothing` și `direction` (`up`, `down`, `both`). `end_color` face trecerea de la o culoare la alta. La `type = "linear"`, `bars` spune prin câte puncte trece linia (2–256); fără el folosește tot semnalul, ceea ce costă mult mai mult pe un TV box.

`data` alege ce se desenează, ca la un aparat de măsură; nimic nu iese din scară:

- `data = "trace"` (la `linear`): linia începe mereu din același loc al undei, deci stă pe loc, iar înălțimea se potrivește singură cu volumul piesei;
- `data = "envelope"` (la `spectrum` sau `ring`): bare cât cel mai tare sunet din fiecare bucată a semnalului; cu `direction = "both"` arată ca un osciloscop cu linii verticale;
- `data = "analyzer"` (la `spectrum` sau `ring`): spectrul detaliat în decibeli, cu accent pe medii ca la auzul omului și puțin zgomot desenat peste, cu `bars` până la 256.

`joined = true` (la `spectrum` în sus) umple spectrul ca o singură formă, fără spații, și leagă vârfurile într-o linie.

```toml
corner_radius = 0            # 0 drept, 1 complet rotunjit (implicit)
segments = 16                # bucăți într-o bară plină; 0 = bare întregi
segment_gap = 0.25
horizontal_stops = [{ at = 0.5, color = "#4F8CFF" }]   # de la jumătatea barelor spre dreapta
vertical_stops = [{ at = 0.6, color = "#FFC93C" }, { at = 0.85, color = "#FF3B3B" }]  # au prioritate
blend_stops = false          # true amestecă culorile
peaks = true                 # marcaje care rămân la nivelul maxim
peak_hold = 0.4              # secunde
peak_fall = 0.6
```

Efectele `glass`, `metal`, `wood`, `charcoal` și `water` sunt materiale: se aplică pe orice componentă și îi păstrează forma. `water` merge și pe toată scena, fără `apply_to`.

`rain`, `snow` și `smoke` sunt atmosferice: acoperă toată scena, câte unul din fiecare într-o presetare, și nu acceptă `apply_to`. Ating toate componentele: ploaia cade printre ele și stropește pe muchiile de sus, zăpada se așază pe muchiile de sus, iar fumul trece prin spatele și prin fața lor. `exclude = ["titlu", "artist"]` le lasă neatinse pe cele numite.

`window_rain` este invers: se pune doar pe componente, cu `apply_to`, și le face geam ud, cu picături care adună, curg și lasă urme.

Pentru cărbune aprins cu flăcări pune `charcoal` și `fire` pe aceeași componentă. Exemple pentru fiecare: `presets/effects/`.

| Efect | Parametri proprii |
|---|---|
| `fire` | `height`, `sides`, `turbulence`, `wind`, `sparks`, `smoke` |
| `glass` | `bevel`, `refraction`, `dispersion`, `frost`, `fill`, `ripples`, `shine`, `color_amount`, `own_color` |
| `metal` | `bevel`, `brushed`, `roughness`, `direction`, `shine`, `own_color` |
| `wood` | `bevel`, `timber` (0 nuc, 1 mahon, 2 stejar deschis), `grain`, `varnish`, `direction`, `shine`, `own_color` |
| `charcoal` | `bevel`, `heat`, `cracks`, `ash`, `direction`, `own_color` |
| `smoke` | `height`, `sides`, `turbulence`, `wind`, `warmth`, `veil` (cât fum trece prin fața componentelor) |
| `rain` | `drops`, `wind`, `splash` (câte picături stropesc pe muchiile de sus), `splash_size`, `splash_height`, `splash_spread`, `splash_drops` (1–10 stropi la o picătură), `splash_light`, `fog`, `lights` (luminile orașului) |
| `window_rain` | `drops`, `fog`, `shine` |
| `snow` | `flakes`, `crystals`, `wind`, `depth` (zăpada de pe componente), `ground` (troienele de jos), `frost`, `sparkle` |
| `water` | `bevel`, `fill` (cât de plină e componenta, de exemplu `"0.4+0.5*bass"`), `waves`, `caustics`, `rays`, `depth`, `bubbles`, `shine`, `own_color` |

### Efecte aplicate pe componente

Orice componentă (`[[image]]`, `[[text]]`, `[[shape]]`, `[[waveform]]`, inclusiv spectrul, și `[[particles]]`) poate primi un `id`. `apply_to` leagă efectul de una sau mai multe componente, iar efectul le urmărește forma, poziția și rotația:

```toml
[[image]]
id = "coperta"
source = "${track.cover}"

[[text]]
id = "titlu"
value = "${track.title}"

[[effect]]
type = "fire"
apply_to = "coperta"

[[effect]]                   # altă instanță, cu alte setări
type = "fire"
apply_to = ["titlu"]         # o listă sau "all" pentru toate componentele
color = "#2A7BFF"
height = 0.5
```

Implicit, efectul se desenează imediat peste componenta lui. `layer = "back"` îl mută imediat în spatele ei. Ordinea componentelor este forme, particule, unde, imagini, text; `z` (număr întreg, implicit 0) o schimbă între orice tipuri, valorile mai mari fiind desenate deasupra. Un `id` inexistent produce o eroare care enumeră componentele disponibile.

### Viteză pe dispozitive slabe

- `coarse = 3` (1–8) la începutul presetului desenează fundalul (`fragment`) de atâtea ori mai mic și îl mărește, pentru cer, ceață sau aurore. Nu merge împreună cu `[feedback]`.
- Efectele care doar adaugă ceva peste imagine (foc, fum, ploaie, ninsoare, metal, lemn) se desenează direct pe ecran, într-un singur pas. Un `shader` propriu care folosește `below()` cere un canvas HDR și costă mult mai mult pe televizoare slabe.
- `aspect = 1.7778` la începutul fișierului spune pentru ce formă de ecran e făcută scena (lățime / înălțime). Pe un ecran de altă formă scena își păstrează forma, centrată, cu margini negre, deci imaginile rămân aliniate.
- `coarse = 2` (1–8) în `[foreground]` desenează shaderul de atâtea ori mai mic și îl mărește. Potrivit pentru lumini moi, nu pentru linii fine.
- `areas = [[stânga, sus, dreapta, jos], ...]` (0–1, maximum 8, fără suprapuneri) în `[foreground]` rulează shaderul doar în acele dreptunghiuri.
- O funcție opțională `foreground_soft(uv) -> vec4f` în același shader se desenează de 4 ori mai mic și se pune deasupra: pentru lumini fără margini. `soft_areas` o limitează la fel la câteva dreptunghiuri.
- `sprites = 34` (până la 4096) în `[foreground]` desenează lucruri mici care se mișcă: `sprite(i) -> Sprite` le așază (`at` în 0–1 de sus din stânga, `up` și `wide` în înălțimi de ecran), iar `sprite_light(c, uv, a, b) -> vec4f` le colorează. Vezi becurile din `presets/themes/park-night.belviz`. Cu `z`, `[foreground]` se desenează între componente, nu deasupra tuturor.
- Un shader `[foreground]` poate desena din copertă: `fg_cover(p, lat) -> vec3f` citește coperta pătrată (p în 0–1 de sus din stânga; `lat` este porțiunea din care se face media, 0 pentru imaginea clară). `fg_ink(i)` și `fg_own(i)` dau cele șase culori principale (i de la 0, cea mai puternică prima): `fg_ink` se poate citi pe negru și are în `w` cât ocupă din copertă, iar `fg_own` este culoarea exactă și are în `w` cât de jos se află (0–1). `fg_light()` este aproape albă. Culorile sunt liniare, iar la schimbarea piesei trec lin în cele noi. `cover = "x/cover.jpg"` este imaginea pentru o piesă fără copertă.
- Un text ia o culoare din copertă cu `color = "${cover.1}"` până la `"${cover.6}"` (aceleași ca `fg_ink`) sau `"${cover.light}"`.
- Ninsoarea la `flakes = 1` are 600 de fulgi, iar ploaia la `drops = 1` are 500 de picături, pe orice ecran.
- `coarse` într-un `[[effect]]` cu `shader` propriu micșorează la fel starea scrisă de `effect_state()`. Pune acolo partea scumpă și moale, iar detaliile fine în `effect()`.
- `area = [stânga, sus, dreapta, jos]` într-un `[[effect]]` aplicat pe scenă îl desenează doar acolo.
- O imagine mare și transparentă este desenată pe bucăți, fără părțile goale. Lasă cât mai mult loc gol în straturile din față.
- O imagine opacă peste tot ecranul, prima în ordine, scutește desenarea scenei de sub ea.
- Aplicația gazdă cere la crearea dispozitivului `belviz::fast_features(&adapter)`; fără ele totul merge, dar mai încet.

### Modificarea shaderului

`cargo run -- --export-effect fire --output presets/focul-meu.wgsl` scrie o copie a shaderului, fără să suprascrie un fișier existent. Apoi:

```toml
[[effect]]
type = "fire"
shader = "focul-meu.wgsl"    # cale relativă la preset
```

Fișierul definește `effect(uv) -> vec4f` (culoare liniară HDR, premultiplicată). Parametrii se citesc prin `fx.height`, `fx.bass`, `fx.time` etc. Funcțiile comune sunt în `src/effects/common.wgsl`: `noise`, `curl`, `fbm`, `glow`, `below(uv)` (imaginea de dedesubt) și `media(uv)` (forma componentelor din `apply_to`). O funcție opțională `effect_state(uv) -> vec4f` păstrează o stare între cadre, citită cu `prev(uv)`; starea se șterge la schimbarea piesei. Pentru `snow`, `rain`, `smoke` și `fire`, `effect_still(uv) -> vec4f` desenează ce stă pe loc (de exemplu zăpada depusă) o singură dată, citit cu `still(uv)`; se redesenează doar când se schimbă straturile sau parametrii, cel mult o dată la 4 cadre. Un efect care nu citește `below(uv)` se desenează direct peste imagine, fără o copie a ecranului. `snow` și `rain` desenează fulgii și picăturile ca imagini mici: `sprite(i)` le așază, iar `sprite_light(c, uv, a, b)` le colorează.

Presetările cu efecte sunt desenate în HDR, cu bloom pe mai multe niveluri. Celelalte presetări folosesc în continuare calea veche, neschimbată.

Pentru capturi și clipuri fără fereastră: `cargo run --release --example preview -- presets/effects/fire.belviz "/cale/piesa.mp3" iesire --at 2,5 --video 10`.

## Editor vizual

Editorul arată presetarea randată de motorul real, cu muzică, și o salvează ca fișier
`.belviz` obișnuit. Este o aplicație separată, deci playerul și biblioteca nu depind de ea.
Deocamdată funcționează doar pe macOS.

```sh
cargo run --release -p belviz-editor                                  # pornește editorul
cargo run --release -p belviz-editor -- presets/now-playing-fire.belviz  # cu o presetare
```

Interfața gata construită este păstrată în `editor/dist`, deci ajunge `cargo`. `npm` este
necesar numai pentru modificarea interfeței din `editor/src` sau pentru aplicația `.app`:

```sh
npm --prefix editor install          # o singură dată
npm --prefix editor run tauri dev    # pornește editorul și reîncarcă interfața la modificări
npm --prefix editor run build        # reconstruiește editor/dist; salvați-l în git cu sursele
npm --prefix editor run tauri build  # creează aplicația .app
```

- **Straturi (stânga):** toate componentele, cu efectele aplicate pe fiecare. Butonul `+`
  adaugă imagini, texte, forme, unde, particule și efecte. Ordinea se schimbă prin tragere.
  Un efect se mută pe alt strat, sau pe toată scena, tot prin tragere.
- **Previzualizare (centru):** un clic selectează componenta. Trageți pentru mutare,
  de colțuri pentru mărime și de punctul de sus pentru rotire. Tastele săgeți mută fin,
  iar `Cmd` ținut apăsat oprește alinierea la centru.
- **Proprietăți (dreapta):** butonul `ƒ` transformă un număr în formulă, de exemplu
  `0.4+0.3*bass`. O valoare greșită este refuzată, cu explicația lângă câmp.
- **Cod:** shaderele și scriptul se aplică cu `Cmd+Enter`. Erorile apar pe linia lor, iar
  ultima imagine corectă rămâne pe ecran.
- **„Customise shader”** salvează lângă presetare o copie a shaderului unui efect integrat.

Comentariile și ordinea blocurilor rămase în fișier se păstrează la salvare. Fișierele
`.milk` se pot deschide, dar se salvează numai ca `.belviz`. Presetarea este desenată la
1080p și micșorată pe ecran, ca mărimile în pixeli să arate ca în rezultatul final.

Teste: `cargo test --workspace`, `npm --prefix editor test` și `npm --prefix editor run e2e`.

## Redare directă MilkDrop (compatibilitate parțială)

```sh
cargo run -- --preset examples/orbit.milk
cargo run -- --preset "/cale/efect.milk" --audio "/cale/piesa.mp3" --auto
cargo run -- --import examples/orbit.milk --output presets/orbit.belviz
```

- `Preset::load` citește direct fișierele `.milk` în motorul BelViz. Playerul nu scrie un fișier intermediar. Fișierele TOML `.belviz` existente se deschid în continuare.
- `--import` salvează un `Document` editabil în `.belviz`: păstrează ecuațiile sursă per cadru și per pixel, sursele HLSL warp/comp, parametrii, obiectele personalizate și resursele de textură. Texturile referite sunt copiate în subdirectorul `textures/` de lângă document. Fișierele existente nu sunt suprascrise: dacă acolo există deja o textură cu același nume, dar cu alt conținut, salvarea se oprește cu o eroare.
- `Document` este modelul comun al ambelor formate. `Document::load` sau `Document::open` citesc `.milk` și `.belviz`, componentele pot fi modificate, `Document::save` scrie documentul fără stare GPU, iar `Document::compile` produce `Preset` pentru redare. `belviz::Document` expune scriptul, forma, undele, particulele, postprocesarea, obiectele texturate și sursele shaderelor.
- Playlistul citește ambele extensii. Pentru nume identice preferă fișierul cerut explicit, apoi versiunea .belviz.
- `projectm_rs::load(path)` și `projectm_rs::parse(name, text)` întorc un obiect `Loaded` cu presetul compilat, avertismente și numărul ecuațiilor. Playerul afișează `report()` în terminal.
- Se citesc secțiunea [preset00], zoom, rot, warp, decay, gamma, poziția, amplitudinea, culoarea, grosimea și opacitatea undei. Modurile 0–15 folosesc geometria MilkDrop descrisă mai jos, iar valorile mai mari se reduc modulo 16 ca în projectM. Sloturile 0–3 acceptă unde și forme cu ecuații proprii. Culorile waveform acceptă acum și trei expresii RGB. Valorile lipsă folosesc aceleași implicituri ca projectM, inclusiv gamma 2, warp 1 și maximizarea culorii undei.
- Se traduc atribuiri numerice per_frame_init_N și per_frame_N în ordine numerică, inclusiv registre q1–q32, variabile auxiliare, funcții trigonometrice, if, above, below, equal, sqr, int și log. Registrele q1–q32 revin la începutul fiecărui cadru la valorile rămase după per_frame_init; variabilele locale proprii persistă. Variabilele necunoscute pornesc de la zero, atribuirile către vol sau dt creează suprascrieri locale, iar aspectx/aspecty urmează projectM. Se aplică limitele BelViz de 256 de variabile totale și 512 instrucțiuni de nivel superior pe secțiune, inclusiv inițializările generate. Parametrii vizuali animați revin la valoarea de bază la începutul fiecărui cadru. Fără PCM, nivelurile audio sunt aproximative. Atenuarea MilkDrop se aplică o dată pe cadru.
- Raportul indică ecuațiile și cheile omise. Compatibilitatea cu limbajul de expresii MilkDrop rămâne parțială. Limita fișierului este 4 MiB.

### Ecuații MilkDrop per_pixel pe GPU

Importatorul citește liniile `per_pixel_N` în ordine numerică și separă atribuirile prin punct și virgulă. Compilează expresiile acceptate în WGSL la încărcare. Funcția `belviz_coord(uv:vec2f) -> vec2f` calculează coordonatele de eșantionare a cadrului precedent.

```ini
per_frame_1=q1=0.01*bass;
per_pixel_1=ripple=sin(12*rad-2*time);
per_pixel_2=zoom=zoom+q1*ripple;
per_pixel_3=rot=rot+0.007*cos(6*ang+time)*rad;
```

- x și y sunt coordonate centrate la 0,5 și ajustate pentru raportul de aspect. rad este distanța față de centru în coordonatele ajustate, cu 1 la mijlocul laturilor scurte. ang este în radiani, de la dreapta în sens antiorar. Convențiile urmează [ghidul MilkDrop](https://www.geisswerks.com/milkdrop/milkdrop_preset_authoring.html).
- zoom, zoomexp, rot, warp, cx, cy, dx, dy, sx și sy controlează local deformarea feedbackului. Registrele q modificate și variabilele temporare din WGSL sunt locale vârfului. Ele pot citi starea calculată de per_frame, fără a o modifica.
- Limita este de 64 de atribuiri GPU, cu 128 de instrucțiuni per expresie și un buget de cod generat. Raportul numără separat ecuațiile de inițializare/cadru și cele per pixel. Expresiile nesuportate sunt omise cu avertisment.
- Grila indexată de 32 × 24 celule folosește 825 de vârfuri și 1.536 de triunghiuri. Rust calculează raza și unghiul la schimbarea dimensiunii. GPU aplică transformările în vertex shader și interpolează coordonatele în fiecare triunghi, inclusiv pentru warp HLSL.
- Importatorul poate păstra în câmpul `ordered` până la patru atribuiri inițiale către variabile locale distincte, independente de poziție, care folosesc intrările audio, timpul și variabilele deja definite sau propria valoare. Ele se execută în Rust pe rânduri, cu stare păstrată între vârfuri și cadre. Dependențele recursive mai complexe rămân o limită de compatibilitate. Etapele HLSL warp și comp au suport parțial.

### MilkDrop 2 — warp și comp

```sh
cargo run -- --preset examples/prismatic.milk
```

Importatorul reunește liniile numerotate warp_N și comp_N în ordine numerică și le activează după regulile de versiune projectM: `MILKDROP_PRESET_VERSION` sub 200 le ignoră, 200 citește `PSVERSION`, iar peste 200 citește `PSVERSION_WARP` și `PSVERSION_COMP`. Fiecare bloc HLSL shader_body este compilat separat cu shaderc în SPIR-V, apoi tradus și validat cu Naga.

- **warp** primește coordonatele uv calculate după ecuațiile per_pixel și coordonatele originale uv_orig. Citește cadrul precedent și controlează propria atenuare. Rezultatul intră în istoric împreună cu formele, particulele și undele.
- **comp** citește scena actuală după desenarea straturilor. Rezultatul merge numai spre afișare, înainte de postprocesarea opțională BelViz și text. Reglajul gamma implicit din import se omite când comp este tradus.
- Sunt disponibile ret, uv, uv_orig, rad, ang, time, fps, frame, texsize, aspect, bass, mid, treb, vol, aspectx/aspecty, registrele q1–q32, tex2D/tex2d cu sampler_main și variantele fc/fw/pc/pw, GetPixel, GetBlur1–3, lum, roam_sin/cos, slow_roam_sin/cos și funcții matematice HLSL. Registrele nedefinite au valoarea zero, iar atribuirile q rămân locale shaderului.
- GetBlur citește nivelurile de blur descrise mai jos. hue_shader este procedural, rand_preset folosește o sămânță fixă, iar benzile _att folosesc nivelurile curente. Tipurile double sunt convertite la float pentru compatibilitate cu Metal. Aceste aproximări pot schimba aspectul vizual.
- Declarațiile globale de variabile devin temporare static și sunt acceptate buclele for, while și do. Sunt excluse directivele de preprocesare, discard, clip, return și asm. Fiecare bloc are limita de 32 KiB. La eroare de traducere, raportul indică etapa omisă. Cealaltă etapă poate fi folosită independent. Buclele nu au o limită de iterații GPU, deci folosește numai presetări de încredere.
- Prima compilare a proiectului poate necesita CMake și un compilator C++ pentru shaderc-sys. Testele GPU se rulează cu `cargo test -- --include-ignored`.

Referință pentru convențiile shaderelor în [ghidul MilkDrop](https://www.geisswerks.com/milkdrop/milkdrop_preset_authoring.html).

### Texturi externe, noise și blur MilkDrop 2

```sh
cargo run -- --preset examples/nebula.milk
BELVIZ_TEXTURES="/cale/MilkDrop2/textures" cargo run -- --preset "/cale/efect.milk"
```

Nebula folosește imaginea `examples/textures/filament.png`, un volum de zgomot animat și cele trei niveluri de blur. Dacă muți presetul, păstrează directorul textures alături de el sau setează BELVIZ_TEXTURES.

```hlsl
sampler sampler_filament;
float4 texsize_filament;
shader_body {
    float2 flow = tex3D(sampler_noisevol_hq, float3(uv, time*0.04)).xy - 0.5;
    float3 pattern = tex2D(sampler_filament, uv + flow*0.1).rgb;
    ret = tex2D(sampler_main, uv).rgb + pattern*GetBlur2(uv);
}
```

- Pentru sampler_filament se caută filament, fără diferențiere între litere mari și mici, în BELVIZ_TEXTURES, textures/ lângă preset, ../textures/ și directorul presetului. Ordinea extensiilor este jpg, jpeg, dds, png, tga, bmp și webp. DDS este limitat la variantele 2D decodabile de biblioteca image. Latura maximă după redimensionare este 2048 px. O imagine lipsă sau ilizibilă produce un avertisment și o textură gri neutră.
- sampler_rand07 alege o imagine la încărcare, iar sampler_rand07_wood restrânge selecția la fișiere cu prefixul wood. Prefixele fw, fc, pw, pc combină filtrare liniară (f) sau nearest (p) cu repetare (w) sau clamp (c). De exemplu, sampler_pw_filament repetă imaginea fără interpolare. texsize_filament.xy conține dimensiunile, iar .zw inversele lor.
- Texturile și volumele au patru canale. noise_lq este 256², noise_lq_lite este 32², noise_mq și noise_hq sunt interpolate cubic la 256² din grile 64² și 32². noisevol_lq este 32³, iar noisevol_hq este interpolat cubic la 32³ dintr-o grilă 8³. Utilizează tex2D pentru imagini și tex3D pentru volume. Datele sunt generate determinist o singură dată la încărcarea presetului.
- La redarea directă, GetBlur1, GetBlur2 și GetBlur3 folosesc niveluri RGBA8 calculate în două treceri gaussiene fiecare. Etapa warp citește nivelurile existente. Înainte de comp, motorul actualizează nivelurile din istoricul cadrului precedent. Ecuațiile de cadru pot schimba intervalele `blur1_min` și `blur1_max` până la `blur3_min` și `blur3_max`, precum și `blur1_edge_darken`.
- Limita este de 15 texturi suplimentare per etapă, incluzând nivelurile de blur și noise. Nucleul de filtrare și generatorul de zgomot sunt aproximări ale efectelor originale. Convențiile de nume și coordonate urmează [ghidul MilkDrop](https://www.geisswerks.com/milkdrop/milkdrop_preset_authoring.html).


### Unde și forme MilkDrop cu ecuații locale

Rulează `cargo run --release -- --preset examples/custom.milk` pentru o undă circulară stereo, un spectru din puncte și opt hexagoane animate. Folosește `--audio piesa.wav` pentru semnal real.

- Motorul creează o undă sau o formă pentru fiecare obiect activ. Execută liniile în ordine numerică, cu maximum 128 de atribuiri pe secțiune.
- `init` rulează o dată pentru fiecare instanță. Variabilele locale definite de utilizator în `per_frame` persistă între cadre. Registrele `t1`–`t8` pornesc la fiecare cadru de la valorile inițializate. Obiectele primesc copii locale ale registrelor globale `q1`–`q32`.
- Undele execută `per_point` în ordine, pentru cel mult 512 puncte. `sample` variază de la 0 la 1. `value1` și `value2` primesc canalele stâng și drept sau spectrul interpolat din 64 de benzi. Aplicația gazdă poate transmite datele prin `Renderer::set_stereo_waveform`. Semnalul mono se duplică pe ambele canale.
- Variabilele temporare se pot transmite între puncte în același cadru. Poziția și culoarea se resetează la fiecare punct. Coordonata `y=0` indică marginea inferioară.
- Formele folosesc `instance` și `num_inst` în `init` și `per_frame`, până la 1024 de instanțe pe slot. Formele texturate citesc cadrul anterior.
- CPU evaluează ecuațiile în ordine pentru a păstra dependențele între puncte. GPU desenează segmentele, punctele, poligoanele, degradeurile și contururile.

### Evaluatorul EEL

Importatorul reunește expresiile continuate pe linii numerotate din aceeași secțiune. Recunoaște constantele `$pi` și `$e`, precum și atribuirile `+=`, `-=`, `*=`, `/=`, `%=` și `^=`. Un `beat` atribuit în ecuațiile globale MilkDrop devine variabilă proprie a presetării.

- CPU și WGSL acceptă `band`, `bor`, `bnot`, `sigmoid(x,k)`, `floor`, `ceil`, puterea `^` și comparațiile `==`, `!=`, `<`, `<=`, `>`, `>=`. Funcțiile logice folosesc un prag de 0,00001 și întorc 0 sau 1.
- Pe CPU, compilatorul calculează în avans subexpresiile constante finite. `if` execută doar ramura selectată, inclusiv când cealaltă conține `rand` sau o operație invalidă. În WGSL, `if` folosește `select`, iar `rand` rămâne indisponibil.
- Limitele se verifică înainte de optimizare. O expresie poate avea cel mult 1024 de octeți și 128 de instrucțiuni înainte de transformarea ramurilor.

### Memorie și bucle EEL

Rulează `cargo run --release -- --preset examples/eel-memory.milk`. Scriptul stochează unghiurile în memoria locală și publică razele calculate din spectru în memoria comună. Unda și cele 16 pentagoane citesc aceleași valori.

- Scriptul principal are 256 de variabile accesibile în WGSL prin `state(0u)` până la `state(255u)`. Fiecare obiect are încă 256 de variabile locale, pe lângă proprietăți și registrele `q` și `t`.
- Registrele `reg00`–`reg99` și `gmegabuf(i)` sunt comune scriptului și obiectelor unui singur renderer. Scrierile se văd în ordinea execuției, întâi scriptul principal, apoi obiectele.
- `megabuf(i)` aparține scriptului principal sau obiectului curent. Instanțele aceleiași forme împart acest buffer. Memoria persistă între cadre și pornește de la zero într-un renderer nou.
- Fiecare buffer are 1 048 576 de celule f32, maximum 4 MiB de date. Prima scriere într-o pagină alocă 1024 de celule. Indicii pozitivi se trunchiază. Citirile în afara intervalului dau zero, iar scrierile se ignoră.
- Buclele sunt instrucțiuni CPU în scripturi și ecuații de obiect. `loop(n, corp)` repetă corpul de cel mult n ori. `while(corp; condiție)` execută corpul cel puțin o dată. `while(condiție)(corp)` verifică mai întâi condiția. Memoria EEL și buclele nu sunt disponibile direct în `per_pixel`. Pentru GPU, copiază rezultatele în variabile ale scriptului principal.

```ini
per_frame_init_1=reg00=0;
per_frame_1=i=0;loop(64,gmegabuf(i)=spectrum(i);i+=1;);
per_frame_2=reg00+=0.01;q1=gmegabuf(0);
```

O buclă se oprește după cel mult 4096 de iterații. Parserul admite cel mult 11 bucle imbricate. Fiecare cadru are un buget comun de 2 000 000 de unități pentru script și obiecte. Fiecare instrucțiune executată costă o unitate plus lungimea expresiilor compilate pe care le evaluează. La epuizare, execuția se întrerupe, iar scrierile deja efectuate rămân valabile. Aplicația gazdă poate verifica `Renderer::eel_limit_reached()` după desenare. Bugetul limitează operațiile, fără a garanta o anumită durată a cadrului.


### Moduri de undă MilkDrop 0–15

La import, blocul `[[waveform]]` cu `type='milkdrop'` păstrează parametrii în `[waveform.milk]`. Modurile 0–7 și 9–15 folosesc 480 de eșantioane din ultimele 576 pentru fiecare canal, cu aliniere între cadre, netezire IIR și interpolare între puncte; modul 8 folosește cele 512 valori spectrale. CPU pregătește coordonatele, iar GPU desenează liniile sau punctele și le combină cu istoricul.

| nWaveMode | Geometrie |
|---|---|
| 0 | Cerc cu rază modulată și racord la închidere |
| 1 | Spirală XY rotativă |
| 2 | Spirograf stereo |
| 3 | Spirograf cu opacitate dependentă de înalte |
| 4 | Linie cu extrapolare din ultimele două puncte |
| 5 | Produse între canale și rotație în timp |
| 6 | Linie înclinată prin wave_mystery |
| 7 | Două linii separate pentru canalele stâng și drept |
| 8 | Linie din spectru, cu amplitudine logaritmică |
| 9 | Milkdrop2077Wave9, linie cu amplitudine mărită |
| 10 | Milkdrop2077WaveX, două linii în X |
| 11 | Milkdrop2077Wave11, două linii deplasate |
| 12 | Milkdrop2077WaveSkewed, formă răsucită |
| 13 | Milkdrop2077WaveStar, stea cu racord la închidere |
| 14 | Milkdrop2077WaveFlower, floare cu racord la închidere |
| 15 | Milkdrop2077WaveLasso, lasou |

Referința este [projectM 4.2.0, revizia 569b46e](https://github.com/projectM-visualizer/projectm/tree/569b46e305eeb7c4c23ba09cd24a471c1e940d90/src/libprojectM/MilkdropPreset/Waveforms). Analiza de volum și înalte folosește benzile BelViz când lipsește PCM. Rasterizarea și feedbackul pot diferi față de OpenGL.


### Feedback și compoziție MilkDrop

Pentru a vedea vectorii de mișcare separat de unda audio, rulează `cargo run --release -- --preset examples/flow-grid.milk`. La import, `milk_fx` păstrează controalele clasice și legăturile cu ecuațiile de cadru.

1. De la al doilea cadru, vectorii se desenează în istoricul precedent cu deplasarea calculată pe baza transformării precedente. Grila are maximum 64 × 48 de poziții. `mv_x`, `mv_y`, `mv_dx`, `mv_dy`, `mv_l` și canalele `mv_r/g/b/a` controlează distribuția și aspectul.
2. Deformarea clasică aplică zoom radial, scalare, patru oscilații warp, rotație și translație. `fWarpAnimSpeed` reglează viteza, iar `fWarpScale` reglează scara. `bTexWrap` alege între repetare și extinderea pixelilor de margine. `decay` se aplică o dată pe cadru. Istoricul clasic RGBA8 limitează acumularea aditivă la intervalul 0–1.
3. Formele și undele sunt urmate de întunecarea centrului și bordurile exterioară și interioară. Parametrii `ob_size`, `ib_size` și culorile RGBA pot fi animați. Bordurile sunt păstrate în istoric.
4. Compoziția clasică suprapune imaginea curentă cu copia redimensionată folosind `echo_zoom` și `echo_alpha`, eșantionată cu quad-ul extins cu o jumătate de pixel ca în projectM. Valorile 0, 1, 2 și 3 pentru `echo_orient` corespund imaginii originale, reflexiei orizontale, verticale și pe ambele axe. Urmează gamma, brighten, darken, solarize și invert. Echo-ul și ajustarea gamma aplică nuanțele de colț ca projectM; fazele BelViz sunt deterministe cu offset 0, iar `fShader` nu este folosit de projectM. Compoziția nu se scrie în istoric. Un shader comp importat înlocuiește această etapă.

### Analiza audio MilkDrop

Pentru presetări importate, trimite ultimele 2048 de eșantioane în ordine cronologică prin `set_stereo_waveform` înainte de `draw`. Varianta mono duplică semnalul pe ambele canale. Folosește timpul piesei în secunde. Motorul folosește ultimele 576 de eșantioane pe canal, aliniază 480 pentru unda clasică și calculează câte 512 valori spectrale. Nivelurile relative pot depăși 1. Ecuațiile și shaderele primesc și `bass_att`, `mid_att`, `treb_att`, `vol` și `vol_att`.

Pentru analiză independentă folosește `belviz::milk_audio::Analyzer::default()`, apoi `push` cu perechi stereo normalizate și `analyze(dt)` o dată pe cadru. Primul cadru are dt zero. Istoricul este local fiecărui analizor. Presetările native și spectrul undelor personalizate păstrează analiza BelViz pe 64 de benzi.
