# Inventarul funcțional projectM pentru BelViz

[Catalog interactiv](index.html) · [Tabel CSV](inventar.csv)

BelViz este motorul comun. Un efect deschis din MilkDrop trebuie să poată fi modificat, extins cu resurse BelViz și salvat explicit în formatul propriu. Sursa projectM definește comportamentul fiecărei operații MilkDrop. Colecția de 558 de presetări servește la verificarea integrării.

## Acoperire și metodă

Referințele sunt [projectM 569b46e305eeb7c4c23ba09cd24a471c1e940d90](https://github.com/projectM-visualizer/projectm/tree/569b46e305eeb7c4c23ba09cd24a471c1e940d90) și [projectm-eval 22fb0cfd8f2dfbcd2b68f2443e7f44e19b32c09a](https://github.com/projectM-visualizer/projectm-eval/tree/22fb0cfd8f2dfbcd2b68f2443e7f44e19b32c09a). Inventarul folosește obiectele Git originale, inclusiv pentru fișierele modificate local de instrumentele de comparație.

| Domeniu | Fișiere | Ce cuprinde |
|---|---:|---|
| src/libprojectM | 204 | Motor, audio, presetări, randare, shadere, interacțiune și sprite-uri |
| src/api | 13 | Interfața publică și versiunea |
| src/playlist | 16 | Liste, filtre, control, evenimente |
| vendor/hlslparser/src | 12 | Tokenizare, arbore, analiză și generare GLSL |
| projectm-eval | 21 | Lexer, gramatică, compilator, memorie, evaluare și API |
| ns-eel2-shim | 2 | Compatibilitate cu apelurile NSEEL |

Am enumerat cu Git toate sursele C/C++, antetele, fișierele de gramatică, shaderele și șabloanele de cod din directoarele de mai sus. Interfața demonstrativă SDL, sistemul de compilare, testele externe și dependențele generale precum glm, glad și stb_image nu fac parte din această delimitare. Funcțiile de gazdă sunt incluse pentru a distinge responsabilitățile, fără a solicita automat un ABI C sau implementarea unui driver OpenGL.

**Cum se citește catalogul.** Cele 2.507 rânduri sunt repere, inclusiv 268 de fișiere, 125 de citiri de câmpuri, 199 de înregistrări explicite de variabile, 40 de funcții EEL publice și 16 moduri de undă. Un câmp poate avea mai multe citiri. Tabelele de registre q și t sunt grupate separat. Liniile BelViz se referă la copia locală din momentul inventarului.

Indexul de simboluri este extras textual. Poate omite implementări inline, macrocomenzi sau semnături împărțite pe linii. Pentru metode și tipuri, coloana BelViz indică locul de investigat la nivel de subsistem. „Nume găsit” înseamnă potrivire lexicală. „Candidat” indică o implementare apropiată ce necesită teste. „Parțial” semnalează diferențe cunoscute sau acoperire incompletă. „Lipsă” indică absența unui echivalent direct identificat. „Alternativă”, „Suport”, „Platformă” și „Interfață” delimitează mecanisme care depind de arhitectură. Niciuna dintre etichete nu certifică paritatea.

## Modelul editabil comun

Modelul este implementat în [src/document.rs](../../src/document.rs). Atât fișierele `.belviz`, cât și presetările `.milk` sunt citite în același `Document`:

- `Document::open`, `Document::load`, `Document::from_toml` și `Document::from_milk` construiesc documentul editabil.
- `projectm_rs::build_document` păstrează ecuațiile per cadru și per pixel, sursele HLSL warp/comp, parametrii `milk_base`, regula de evaluare projectM, obiectele personalizate, unda, blurul și resursele. `compile_document` produce starea temporară de redare.
- `Document::compile` întoarce `Preset`, iar `Document::save` scrie TOML fără stare GPU și copiază texturile referite în subdirectorul `textures/` de lângă document. Transferul imaginilor și fonturilor externe din blocurile `[[image]]` și `[[text]]` rămâne o decizie separată; ele păstrează căile relative.
- Interfața din linia de comandă `--import FILE.milk [--output FILE.belviz]` folosește acest document și păstrează fișierele existente.
- Testele de acceptare sunt în `document::tests`: scenă texturată cu ecuație și feedback deschisă din ambele formate, modificare de rază, adăugare de particule, salvare în alt director, redeschidere fără sursa `.milk`, comparare de randare cu același timp și audio, și încărcarea fișierelor vechi cu `milk_object` și `milk_fx`.

## Corespondența funcțională și probele izolate

Ordinea de mai jos urmărește dependențele. Fiecare probă trebuie să poată rula cu date sintetice, înainte de citirea unui preset din colecție. Căile de referință se găsesc după numele clasei în catalog.

| Funcție în sursă | BelViz actual | Diferență sau verificare necesară |
|---|---|---|
| PresetState, Constants | projectm-rs/mod.rs, milk_fx.rs | Comparație câmp cu câmp la inițializare, înainte de primul script. 32 q, 8 t, câte 4 forme și unde personalizate. |
| PCM, MilkdropFFT, Loudness, WaveformAligner | milk_audio.rs, audio.rs | Compară impuls, sinus, tăcere și semnale diferite pe canale. Verifică fereastra de 576, alinierea celor 480 de valori, FFT de 1024, 512 componente spectrale și atenuarea la rate diferite. |
| TimeKeeper, RenderContext | main.rs, playlist.rs, script.rs | Urmărește frame, fps, time și progress la primul cadru, după pauză, redimensionare și schimbare de presetare. |
| Scanner.l, Compiler.y | expr.rs, eel.rs | Verifică precedența, asociativitatea, conversiile, comparațiile și efectele secundare. Pentru 8*5%3, gramatica referinței grupează 8*(5%3), iar parserul actual grupează (8*5)%3. Rezultatele așteptate sunt 16 și 1. |
| TreeFunctions, MemoryBuffer | expr.rs, eel.rs | Lipsesc formele apelabile assign, invsqrt, exec2, exec3, freembuf, memcpy și memset. Verifică indexarea, copierea cu suprapunere, resetările și separarea reg00–reg99, megabuf și gmegabuf. Păstrează limitele de siguranță și raportează depășirea lor. |
| PerFrameContext și contexte de obiect | script.rs, custom.rs | Verifică q după init, t după inițializarea fiecărui obiect, variabile citite înainte de scriere și efectul dintre două instanțe. Compară fiecare etapă, inclusiv după resetare. |
| PerPixelContext, PerPixelMesh | milk_grid.rs, milk_mesh.wgsl, milk_pixel.wgsl | Grila actuală are 32×24 celule, cel mult patru acumulatoare ordonate și un buget de 64 de ecuații GPU. Verifică ordinea pe rânduri, rand, starea la schimbarea cadrului și dimensiuni alternative. |
| MilkdropShader și HLSLParser | hlsl.rs, milk_hlsl.hlsl, milk_samplers.rs | Referința produce GLSL. BelViz folosește shaderc și Naga. Compară expresii scalare și vectoriale, matrici, rotații, funcții ajutătoare, preprocesare și ieșirile fiecărei etape. Bugetul actual este de 512 iterații comune. |
| TextureManager, TextureSamplerDescriptor | milk_textures.rs, milk_samplers.rs | Verifică ordinea căutării, cache, aliasuri, rand cu prefix, samplerul principal, filtrarea punctuală sau liniară și repetarea sau limitarea coordonatelor. |
| MilkdropNoise, PresetState, rand | milk_noise.rs, milk_seed.rs, expr.rs | Verifică întâi generarea independentă. Aceeași textură furnizată ambelor implementări verifică numai încărcarea și eșantionarea. Compară ordinea apelurilor aleatorii pe cadru și pe obiect. |
| Framebuffer, CopyTexture, BlendMode | lib.rs, custom.wgsl | Verifică orientarea verticală, UV la centrele pixelilor, precizia țintelor și alfa stocată după straturi translucide. Folosește un caroiaj asimetric și valori de culoare cunoscute. |
| MotionVectors | milk_fx.rs, milk_vectors.wgsl | PresetState citește bMotionVectorsOn ca valoare inițială pentru mv_a. BelViz are implicit mv_a zero. Verifică atât prezența cât și absența unei suprascrieri explicite, primul cadru și redimensionarea. |
| BlurTexture, GetBlur1–3 | milk_blur.rs, milk_blur.wgsl, milk_hlsl.hlsl | Sunt prezente istoricul anterior și perechile de eșantioane. Lipsesc echivalențe pentru scara și deplasarea progresivă a intervalelor și reconstrucția GetBlur. Compară toate cele șase ținte cu intervale diferite de [0,1], gradient, impuls și margini. |
| CustomShape | custom.rs, custom.wgsl | Referința pornește cu raza 0,1, centru roșu opac și margine verde transparentă. BelViz folosește raza 0,2, alb și copierea culorii centrale. Lipsește selecția imaginii proprii prin shapecode_N_image. Testează și UV, aspectul, conturul, adunarea și instanțele. |
| CustomWaveform | custom.rs, custom.wgsl | Referința citește spectrul complet și aplică separarea, scala globală și filtrarea. Calea actuală a undelor personalizate interpolează 64 de benzi. Compară value1, value2, sample, vârfurile intermediare și culorile pentru puncte și linii. |
| Waveform, Waveforms/Factory | milk_wave.rs, milk_wave.wgsl | Toate cele 16 moduri au candidați. Compară punctele înainte de rasterizare, alfa, modurile 2 și 3 cu volum diferit, modul 8 cu spectru și modurile 9–15. |
| DarkenCenter, Border | milk_fx.rs, milk_border.wgsl | Verifică ordinea, gradientul central, grosimea, alfa și colțurile la rezoluții pare și impare. |
| FinalComposite, VideoEcho, Filters | milk_comp.wgsl, milk_echo.wgsl, milk_hlsl.hlsl | Compară calea clasică, shaderul gol și shaderul explicit. Verifică gamma, ordinea filtrelor, orientarea ecoului, hue_shader și separarea imaginii finale de feedback. |
| PresetFileParser, EquationCode | projectm-rs/mod.rs | Referința păstrează prima cheie duplicată, acceptă spațiu sau egal, oprește seriile numerotate la primul gol și tratează două sintaxe de comentarii. BelViz folosește hărți cu suprascriere și parcurge și cheile ulterioare. Verifică și versiunile 100, 200 și 201. |
| PresetTransition, TransitionShaders | - | Scos: presetările se schimbă direct. |
| Playlist, Filter, Item | playlist.rs | Verifică navigarea, ordinea, filtrele, erorile, sincronizarea și reacția la schimbări de listă. |
| TouchRenderer, UserSprites | main.rs, media.rs | Nu s-a identificat un echivalent complet pentru undele tactile și sprite-urile controlate prin init și code. Separă aceste extensii ale gazdei de semantica unui fișier .milk. |
| ProjectM, fabrici, API și platformă | lib.rs, main.rs, playlist.rs | Verifică gazda, resursele, pornirea fără presetare, diagnosticarea, durata de viață și redimensionarea. Rezolvarea procedurilor GL este specifică platformei originale. |

## Ordinea cadrului de referință

[MilkdropPreset::RenderFrame](https://github.com/projectM-visualizer/projectm/blob/569b46e305eeb7c4c23ba09cd24a471c1e940d90/src/libprojectM/MilkdropPreset/MilkdropPreset.cpp#L118) stabilește punctele de comparație.

1. Actualizează datele audio, dimensiunile, formatul și starea per cadru.
2. Desenează vectorii pe istoricul anterior după primul cadru. Pregătește orientarea texturii principale.
3. Aplică deformarea pe grilă în ținta curentă și salvează coordonatele pentru vectori.
4. Actualizează blurul din cadrul anterior. Deformarea tocmai executată a văzut blurul deja disponibil.
5. Desenează formele personalizate, undele personalizate, unda standard, centrul, marginile și interacțiunile tactile.
6. Compune pentru afișare și schimbă rolurile țintelor. Verifică separat ce rămâne pentru cadrul următor.

## Când considerăm o componentă verificată

Se înregistrează intrarea, configurația, valorile din ambele motoare și prima abatere. Se verifică întâi repetabilitatea fiecărui motor separat. O instrucțiune omisă sau o resursă lipsă rămâne o problemă chiar dacă imaginea finală pare apropiată. O diferență GPU se acceptă doar după izolarea ei de logică, precizie CPU și stare. Se păstrează testele native și testele fișierelor convertite anterior.

La final se rulează toate cele 558 de presetări și se examinează individual abaterile. Clasamentul existent este o măsurătoare anterioară inventarului. Nu certifică funcționalitatea componentelor și nu stabilește ordinea portării.
