@group(1) @binding(0) var picture: texture_2d<f32>;
@group(1) @binding(1) var glow1: texture_2d<f32>;
@group(1) @binding(2) var glow2: texture_2d<f32>;
@group(1) @binding(3) var glow3: texture_2d<f32>;
@group(1) @binding(4) var glow4: texture_2d<f32>;
@group(1) @binding(5) var glow5: texture_2d<f32>;
@group(1) @binding(6) var glow6: texture_2d<f32>;
@group(1) @binding(7) var linear: sampler;
const PI = 3.14159265;
const TAU = 6.2831853;

// --- the music, from the script ---
fn pulse() -> f32 { return state(0u); }
fn band(x: f32) -> f32 {
    let v = clamp(x, 0., 1.) * 15.;
    let i = min(u32(v), 14u);
    return mix(state(3u + i), state(4u + i), fract(v));
}
fn level(x: f32) -> f32 { return clamp(band(x) * mix(state(23u), state(21u) * mix(1., .75, clamp(x, 0., 1.)), smoothstep(.12, .50, x)), 0., 1.); }
fn bass() -> f32 { return clamp(.5 * (level(0.) + level(.08)), 0., 1.); }
fn now() -> f32 { return state(24u); }
fn beats() -> u32 { return u32(state(25u) + .5); }
fn since() -> f32 { return state(26u); }
fn trip() -> f32 { return state(27u); }
// The pattern changes every sixteen beats; this is how far the new one has come.
fn part(n: u32) -> u32 { return (beats() / 16u) % n; }
fn fresh() -> f32 { return select(1., smoothstep(0., .45, since()), beats() % 16u == 0u); }

// Two strong colors at a time, on black; other two every thirty-two beats.
fn pair(k: u32, second: bool) -> vec3f {
    var a = array<vec3f, 10>(vec3f(1., .015, .30), vec3f(0., .42, 1.), vec3f(1., .17, .0), vec3f(.13, .06, 1.), vec3f(.42, .01, 1.), vec3f(1., .38, .01),
        vec3f(.06, 1., .10), vec3f(.55, .0, 1.), vec3f(1., .01, .02), vec3f(.05, .62, 1.));
    return a[(k % 5u) * 2u + select(0u, 1u, second)];
}
fn ink(x: f32) -> vec3f {
    let k = beats() / 32u;
    let v = smoothstep(0., 1., clamp(x, 0., 1.));
    let c = mix(pair(k, false), pair(k, true), v);
    if (beats() % 32u != 0u) { return c; }
    return mix(mix(pair(k + 4u, false), pair(k + 4u, true), v), c, smoothstep(0., .4, since()));
}
// Goes from one to the other and back.
fn both(x: f32) -> vec3f { return ink(abs(fract(x) * 2. - 1.)); }
// True for one picture on every beat.
fn stamp() -> bool { return since() < 1.5 * max(frame.motion.x, .001); }
fn hash(p: vec2f) -> f32 { let q = fract(p * vec2f(.1031, .1030)); let r = q + dot(q, q.yx + 33.33); return fract((r.x + r.y) * (r.x * 7.13 + r.y * 3.71)); }
fn noise(p: vec2f) -> f32 {
    let i = floor(p); let f = fract(p); let u = f * f * (3. - 2. * f);
    return mix(mix(hash(i), hash(i + vec2f(1., 0.)), u.x), mix(hash(i + vec2f(0., 1.)), hash(i + 1.), u.x), u.y);
}
fn fbm(p: vec2f) -> f32 { return .55 * noise(p) + .28 * noise(p * 2.03 + 7.1) + .17 * noise(p * 4.1 + 3.7); }
fn turn(p: vec2f, a: f32) -> vec2f { let c = cos(a); let s = sin(a); return vec2f(p.x * c - p.y * s, p.x * s + p.y * c); }
// The middle is 0, up is 1, the sides are the aspect.
fn place(at: vec2f) -> vec2f { return (at * 2. - frame.size) / frame.size.y * vec2f(1., -1.); }

// --- glow: halves going down, soft sums coming up ---
fn half_of(t: texture_2d<f32>, at: vec4f) -> vec4f {
    let px = 1. / vec2f(textureDimensions(t));
    let uv = at.xy * 2. * px;
    var sum = textureSampleLevel(t, linear, uv, 0.) * 4.;
    sum += textureSampleLevel(t, linear, uv + px, 0.) + textureSampleLevel(t, linear, uv - px, 0.);
    sum += textureSampleLevel(t, linear, uv + px * vec2f(1., -1.), 0.) + textureSampleLevel(t, linear, uv - px * vec2f(1., -1.), 0.);
    return min(sum / 8., vec4f(30.));
}
fn double_of(t: texture_2d<f32>, at: vec4f) -> vec4f {
    let px = 1. / vec2f(textureDimensions(t));
    let uv = at.xy * .5 * px;
    var sum = vec4f(0.);
    for (var y = -1; y <= 1; y++) { for (var x = -1; x <= 1; x++) {
        sum += textureSampleLevel(t, linear, uv + px * vec2f(f32(x), f32(y)), 0.) * f32((2 - abs(x)) * (2 - abs(y)));
    } }
    return sum / 16. * .92;
}
@fragment fn down1(@builtin(position) p: vec4f) -> @location(0) vec4f { return half_of(picture, p); }
@fragment fn down2(@builtin(position) p: vec4f) -> @location(0) vec4f { return half_of(glow1, p); }
@fragment fn down3(@builtin(position) p: vec4f) -> @location(0) vec4f { return half_of(glow2, p); }
@fragment fn down4(@builtin(position) p: vec4f) -> @location(0) vec4f { return half_of(glow3, p); }
@fragment fn down5(@builtin(position) p: vec4f) -> @location(0) vec4f { return half_of(glow4, p); }
@fragment fn down6(@builtin(position) p: vec4f) -> @location(0) vec4f { return half_of(glow5, p); }
@fragment fn up5(@builtin(position) p: vec4f) -> @location(0) vec4f { return double_of(glow6, p); }
@fragment fn up4(@builtin(position) p: vec4f) -> @location(0) vec4f { return double_of(glow5, p); }
@fragment fn up3(@builtin(position) p: vec4f) -> @location(0) vec4f { return double_of(glow4, p); }
@fragment fn up2(@builtin(position) p: vec4f) -> @location(0) vec4f { return double_of(glow3, p); }
@fragment fn up1(@builtin(position) p: vec4f) -> @location(0) vec4f { return double_of(glow2, p); }

// A ballroom in 1925. The hall is two pictures, all lamps on and all lamps off; the crystal, the columns, the
// glasses, the stage and the gold in the floor are switched between them. Beams, sparks and paper are computed.
@group(1) @binding(10) var lit: texture_2d<f32>;
@group(1) @binding(11) var dark: texture_2d<f32>;
@group(1) @binding(12) var parts: texture_2d<f32>; // empty air, floor, and column, table, stage or curtain
const PIC = vec2f(1672., 941.);
const SUN = vec2f(835.5, 600.);
const STAR = vec2f(839., 925.);
const GOLD = vec3f(1., .36, .022);
const WINE = vec3f(1., .66, .28);
const GREEN = vec3f(.0, .42, .17);
fn linear_of(c: vec3f) -> vec3f { return c * (c * (c * .305306 + .682171) + .012523); }
fn pic(t: texture_2d<f32>, q: vec2f) -> vec3f { return linear_of(textureSampleLevel(t, linear, q / PIC, 0.).rgb); }
fn hit(d: f32, fall: f32) -> f32 { return smoothstep(-.25, .25, d) * exp(-max(d, 0.) * fall); }
// --- the fan of light behind the stage ---
fn ray(a: f32, at: f32, w: f32) -> f32 { let d = abs(a - at) / w; return smoothstep(1., .55, d) * (.55 + .45 * smoothstep(1., 0., d)); }
fn soft(d: f32, w: f32) -> f32 { let x = max(1. - d / w, 0.); return x * x * (3. - 2. * x) * .75 + .25 * smoothstep(0., .12, x); }
fn beams(q: vec2f) -> vec3f {
    let o = q - SUN;
    if (o.y > 0.) { return vec3f(0.); }
    let r = length(o);
    let a = atan2(o.x, -o.y);
    let k = part(4u);
    let s = since();
    let b = beats();
    let t = frame.time;
    var gold = 0.; var green = 0.;
    if (k == 0u) {
        // Each ray is a note, low ones in the middle.
        let n = 13.;
        let x = (a / 1.42 + 1.) * .5 * n;
        let id = floor(x);
        let l = level(abs(id - 6.) / 6. * .9);
        gold = soft(abs(fract(x) - .5), .30) * step(abs(a), 1.42) * (.08 + 1.2 * l * l) * smoothstep(1., .75, r / (260. + 560. * l));
    } else if (k == 1u) {
        // The whole fan turns, green in between.
        let x = a / .235 + trip() * .28;
        gold = soft(abs(fract(x) - .5), .23) * (.55 + .5 * pulse());
        green = soft(abs(fract(x + .5) - .5), .10) * (.35 + .5 * bass());
    } else if (k == 2u) {
        // Every other ray on every beat, and a ring of light that runs outwards.
        let x = a / .205 + .5;
        let odd = (u32(i32(floor(x)) + 64) + b) % 2u;
        gold = soft(abs(fract(x) - .5), .29) * (.12 + select(0., 1.05, odd == 0u) * exp(-s * 1.3));
        gold += .8 * exp(-pow((r - 240. - s * 900.) / 60., 2.)) * soft(abs(fract(x) - .5), .29);
    } else {
        // Search lights.
        for (var i = 0; i < 4; i++) {
            let f = f32(i);
            let w = .95 * sin(trip() * .30 + f * 1.25) * (1. - .1 * f);
            gold += (ray(a, w, .062) + ray(a, -w, .062)) * (.50 + .55 * level(.15 * f));
        }
        green = (ray(a, 1.1 * cos(trip() * .21), .05) + ray(a, -1.1 * cos(trip() * .21), .05)) * .9;
    }
    let smoke = .15 + 1.25 * fbm(vec2f(a * 4. + t * .05, r * .006 - t * .10));
    let fall = exp(-(r - 200.) / 175.) * 1.0 * smoothstep(800., 380., r);
    let fade = (.30 + .85 * now() + .25 * pulse()) * mix(1., fresh(), .6);
    return (GOLD * gold + GREEN * 1.3 * green) * fall * smoke * fade + GOLD * exp(-r / 120.) * .13 * (.4 + pulse());
}
// --- the chandelier: which ring of crystal ---
fn ring(q: vec2f) -> f32 {
    var e = array<vec3f, 5>(vec3f(52., 138., 248.), vec3f(112., 170., 198.), vec3f(167., 207., 142.), vec3f(220., 246., 93.), vec3f(262., 267., 51.));
    let x = q.x - 835.;
    var n = 0.;
    for (var i = 0; i < 5; i++) {
        let g = e[i]; let u = x / g.z;
        if (abs(u) < 1. && q.y > g.y - (g.y - g.x) * sqrt(1. - u * u)) { n = f32(i) + 1.; }
    }
    return n;
}
fn crystal(q: vec2f) -> f32 {
    let n = ring(q);
    let k = (beats() / 16u) % 3u;
    var v = 0.;
    if (k == 0u) { v = .35 + 1.0 * level((5. - n) / 5. * .85); }              // rings are notes
    else if (k == 1u) { v = .35 + 1.15 * hit(since() * 13. - (5. - n), .42); } // every beat climbs up
    else {
        let x = clamp((q.x - 835.) / 250., -1., 1.);
        let turn_ = asin(x) * 1.6 + trip() * 1.1 * select(-1., 1., i32(n) % 2 == 0);
        v = .40 + 1.0 * pow(.5 + .5 * cos(turn_ * 2.), 2.);                     // light walks round
    }
    return v * (.45 + .6 * now()) + .22 * pulse();
}
fn sparks(q: vec2f) -> vec3f { // glints of the cut glass
    var c = vec3f(0.);
    for (var i = 0; i < 2; i++) {
        let size = select(26., 17., i == 1);
        let id = floor(q / size);
        let h = hash(id + f32(i) * 31.);
        let at = (id + .25 + .5 * vec2f(hash(id + 3.), hash(id + 8.))) * size;
        let on = pow(max(sin(frame.time * (1.2 + 2.5 * h) + h * 60. + trip() * 1.5), 0.), 14.) * step(.45, h);
        let o = abs(q - at);
        let star = exp(-(o.x + o.y) * .55) * 1.4 + exp(-o.x * 1.4 - o.y * .16) * .8 + exp(-o.y * 1.4 - o.x * .16) * .8;
        let tint = mix(vec3f(1., .80, .50), .5 + .5 * cos(TAU * (h * 3. + vec3f(0., .33, .67))), .35);
        c += tint * star * on;
    }
    return c * (.35 + 1.1 * level(.8) + .5 * pulse());
}
// --- gold paper in the air ---
fn paper(q: vec2f) -> vec4f {
    let t = frame.time;
    var c = vec4f(0.);
    for (var i = 0; i < 4; i++) {
        let f = f32(i);
        let size = 74. + 46. * f;
        var p = q + vec2f(18. * sin(t * .5 + f * 2. + q.y * .006), -t * (34. + 24. * f));
        p.x += f * 131.;
        let id = floor(p / size);
        let h = hash(id + f * 19.); let g = hash(id + f * 19. + 5.5);
        if (h > .20 + .42 * now()) { continue; }
        let o = p - (id + .28 + .44 * vec2f(g, hash(id + 2.2))) * size;
        let w = turn(o, g * 40. + t * (.7 + 1.6 * g) * select(-1., 1., g > .5));
        let flip = cos(t * (2. + 3.5 * h * 3.) + g * 50.);
        let half_ = vec2f(3.6 + 1.9 * f, (2.0 + 1.1 * f) * max(abs(flip), .12));
        let e = max(abs(w.x + w.y * .25) - half_.x, abs(w.y) - half_.y);
        let m = smoothstep(.8, -.6, e);
        let shine = .16 + .60 * abs(flip) + 1.6 * pow(max(flip, 0.), 10.);
        let color = mix(GOLD, WINE, pow(max(flip, 0.), 6.)) * shine * (.45 + .55 * now() + .35 * pulse());
        c = vec4f(mix(c.rgb, color, m), max(c.a, m));
    }
    return c;
}
@fragment fn draw(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let q = at.xy / frame.size * PIC;
    let t = frame.time;
    let what = textureSampleLevel(parts, linear, q / PIC, 0.).rg;
    let code = u32(textureLoad(parts, vec2i(clamp(q, vec2f(0.), PIC - 1.)), 0).b * 255. / 32. + .5);
    let on = pic(lit, q);
    let off = pic(dark, q);
    let more = max(on - off * .2, vec3f(0.));
    let x = abs(q.x - 836.);
    let s = since();
    let house = .30 + .50 * now() + .30 * pulse();
    let near = x > 640.;
    // The columns fill with light from the foot, the two in front with the bass.
    let meter = level(select(.24, .03, near));
    let flame = .80 + .20 * noise(vec2f(t * 5., select(3., 9., q.x > 836.) + select(0., 20., near)));
    var v = house;
    var add = vec3f(0.);
    if (what.y > .5) {
        // Marble. First what the lamps leave on it, then the gold rays.
        let o = (q - STAR) * vec2f(1., 1.75);
        let r = length(o);
        let gold = smoothstep(1.7, 2.6, off.r / max(off.b, .002)) * smoothstep(.008, .03, off.r);
        v = house;
        if (x > 470.) { v = .22 + .95 * meter * flame + .15 * pulse(); }
        if (x > 560. && x < 680.) { v = .30 + .9 * hit(s * 5. - 1.2, .8) + .3 * now(); }
        var a = atan2(o.x, -o.y);
        let one = clamp(abs(a) / 1.45, 0., 1.);
        let wave_ = exp(-pow((r - 90. - s * 1150.) / 130., 2.)) * exp(-s * .7);
        let k = (beats() / 16u + 2u) % 3u;
        var w = 0.;
        if (k == 0u) { let l = level(one * .85); w = .12 + 1.15 * smoothstep(1., .8, r / (120. + 900. * l)) * (.3 + l); }
        else if (k == 1u) { w = .22 + 1.5 * wave_ + .25 * now(); }
        else { let n = i32(round(a / .37)) + 32; w = .14 + 1.1 * select(0., exp(-s * 1.4), (u32(n) + beats()) % 2u == 0u) + .5 * wave_; }
        if (r < 160.) { w = .35 + .55 * now() + .8 * pulse(); }
        v = mix(v, w * (.55 + .6 * now()), gold);
        // The beams and the crystal seen in the polish.
        let deep = q.y - 640.;
        let n = vec2f(q.x * .03, q.y * .34);
        let torn = noise(n) - .5;
        let up = vec2f(q.x + torn * (8. + deep * .10), 600. - deep * 1.25 + (noise(n * 1.9 + 9.) - .5) * 18.);
        let gloss = (.03 + .22 * noise(vec2f(q.x * .02, q.y * .16))) * smoothstep(0., 40., deep);
        add += beams(up) * gloss;
        if (abs(up.x - 835.) < 250. && up.y < 296.) { add += max(pic(lit, up) - .02, vec3f(0.)) * crystal(up) * gloss * .8; }
    } else if (q.y < 300. && x < 252.) {
        v = crystal(q) * 1.05;
        add += sparks(q) * smoothstep(.06, .35, on.r);
    } else if (code == 1u) {
        let top = select(262., 132., near); let foot = select(590., 600., near);
        let h = (foot - q.y) / (foot - top);
        if (q.y < top) { v = (.45 + .45 * now() + .55 * pulse()) * flame * 1.15; }
        else { v = .16 + 1.15 * smoothstep(.16, -.10, h - meter * 1.08) + .12 * house; }
    } else if (code == 2u) {
        // Light runs down through the glasses like the wine.
        let row = (q.y - 420.) / 150.;
        if (row < 1.) {
            v = .42 + .35 * now() + 1.15 * hit(s * 3.6 - row * 1.1, 2.2);
            add += sparks(q * 1.35) * smoothstep(.10, .45, on.r) * .8;
        } else { v = .35 + .75 * level(.35) + .2 * pulse(); }
    } else if (code == 3u) {
        let o = q - vec2f(835.5, 575.);
        if (q.y > 576.) {
            // Edges of the steps: the light runs out from the middle, one step after the other.
            let n = select(select(2., 1., q.y < 621.), 0., q.y < 594.);
            v = .28 + .25 * now() + 1.25 * hit(s * 5.5 - n * .45 - x / 330., 1.5);
        } else if (x < 172. && length(o) < 225.) {
            // The sun on the stage: its fields are notes, its tower is a meter.
            let l = level(clamp(abs(atan2(o.x, -o.y)) / 1.5, 0., 1.) * .8);
            v = .30 + 1.0 * l + .2 * pulse();
            if (x < 66.) { v = .25 + 1.15 * smoothstep(.10, -.06, (575. - q.y) / 205. - level(.05 + .35 * floor(x / 17.) / 4.)); }
        } else { v = .45 + .45 * now() + .35 * pulse(); }
        // The big drum.
        let d = length((q - vec2f(1017., 547.)) / vec2f(27., 27.));
        add += WINE * smoothstep(1., .85, d) * pulse() * .55 * step(q.x, 1045.);
    } else if (code == 4u) {
        // Velvet, with folds that move a little in the light.
        v = .45 + .35 * now() + .55 * bass() * (.5 + .5 * sin(q.x * .05 + t * .7));
    }
    var c = off * .16 + more * v * 1.12 + add;
    // Beams stand in the empty air behind everything.
    if (what.x > .004) { c += beams(q) * what.x; }
    // Glow round the crystal, and a fine golden mist.
    let g = length((q - vec2f(835., 110.)) * vec2f(.75, 1.));
    c += GOLD * exp(-g / 100.) * .05 * (.3 + now() + .6 * pulse()) * (.6 + .8 * fbm(q * .006 + t * .05));
    c += GOLD * exp(-abs(q.y - 632.) / 34.) * smoothstep(620., 250., x) * fbm(q * vec2f(.006, .02) + vec2f(t * .05, 0.)) * .10 * (.4 + now());
    let p = paper(q);
    c = mix(c, p.rgb, p.a);
    return vec4f(c * 1.12, 1.);
}
