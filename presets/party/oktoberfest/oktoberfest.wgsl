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


// A beer tent before the guests come. The place is three pictures: lamps on, all lamps off, and only white lamps on
// cloth, wood and stage, which get their colors here. Splashing beer, paper and dust are a simulation; foam, bubbles,
// the flood of beer, playing instruments, notes, spotlights and what the floor mirrors are computed.
struct Bit { move_: vec4f, life: vec4f } // place and speed; age, length of life, kind
@group(1) @binding(10) var lit: texture_2d<f32>;
@group(1) @binding(11) var dark: texture_2d<f32>;
@group(1) @binding(12) var accent: texture_2d<f32>;
@group(1) @binding(13) var parts: texture_2d<f32>; // floor, cloth of the roof, night sky
@group(1) @binding(14) var stage: texture_2d<f32>; // wreaths, instruments, mugs
@group(1) @binding(20) var<storage, read_write> bits: array<Bit>;
@group(1) @binding(21) var<storage, read> bits_read: array<Bit>;
@group(1) @binding(22) var fire: texture_2d<f32>;  // unused, gold, two colors of paper
@group(1) @binding(23) var ids: texture_2d<f32>;   // cloth in front of the stage, inside of the stage
const PIC = vec2f(1672., 941.);
const FOOT = 624.; // where the stage meets the floor
const BEER = vec3f(1., .47, .045);
const CREAM = vec3f(1., .82, .58);
const GOLD = vec3f(1., .46, .06);
const BLUE = vec3f(.01, .20, 1.);
const RED = vec3f(1., .05, .03);
const HOP = vec3f(.30, .85, .04);
const FLAME = vec3f(1., .34, .055);
fn linear_of(c: vec3f) -> vec3f { return c * (c * (c * .305306 + .682171) + .012523); }
fn pic(t: texture_2d<f32>, q: vec2f) -> vec3f { return linear_of(textureSampleLevel(t, linear, q / PIC, 0.).rgb); }
// How far the new colors have come; it has its own clock, so that the next beat does not cut it short.
fn change() -> f32 { return smoothstep(0., .9, state(29u)); }


fn duo_of(k: u32, second: bool) -> vec3f { // two colors at a time, other two every sixteen beats
    let p = k % 4u;
    if (second) { return select(GOLD, BLUE, p == 0u); }
    return select(select(select(BLUE, HOP, p == 2u), RED, p == 1u), GOLD, p == 0u);
}
fn duo(second: bool) -> vec3f { let k = beats() / 16u; return mix(duo_of(k + 3u, second), duo_of(k, second), change()); }
fn drop() -> f32 { return state(33u); } // seconds since the bass came back
fn go() -> f32 { return smoothstep(.36, .70, state(31u)) * smoothstep(.15, .50, now()); } // the song is in full swing
fn boom(fall: f32) -> f32 { return smoothstep(0., .03, drop()) * exp(-drop() * fall); }
fn phase() -> f32 { return min(since() / max(state(30u), .2), .999); }
fn kick() -> f32 { return smoothstep(0., .03, since()) * exp(-since() * 5.5) * mix(.30, 1., go()); }
fn tick(n: u32) -> u32 { return beats() * n + u32(phase() * f32(n)); } // steps between the beats
fn after(n: u32) -> f32 { return fract(phase() * f32(n)); }
fn look() -> u32 { return (beats() / 8u) % 4u; } // the show changes every eight beats
// Every sixty-four beats the tent holds its breath for a moment, and then: Prosit!
fn master() -> f32 { return select(1., mix(1., .16, smoothstep(.10, .40, phase())), beats() % 64u == 63u && go() > .4); }

// --- splashing beer, paper, dust ---
const BITS = 45056u;
fn pcg(v: u32) -> u32 { let s = v * 747796405u + 2891336453u; let w = ((s >> ((s >> 28u) + 4u)) ^ s) * 277803737u; return (w >> 22u) ^ w; }
var<private> seed: u32;
fn rnd() -> f32 { seed = pcg(seed); return f32(seed >> 8u) / 16777216.; }
// Six mugs: middle, half width, top of the foam, where the beer begins.
fn mug(i: u32) -> vec4f {
    if (i < 3u) { return select(select(vec4f(254., 36., 657., 692.), vec4f(178., 32., 653., 689.), i == 1u), vec4f(107., 31., 641., 673.), i == 0u); }
    return select(select(vec4f(1557., 32., 651., 684.), vec4f(1494., 21., 663., 697.), i == 4u), vec4f(1433., 39., 665., 704.), i == 3u);
}
// How hard a mug splashes: one after the other, left against right, or all together.
fn prost(k: u32) -> f32 {
    let b = beats(); let l = look(); var mine = b % 2u == 0u;
    if (l == 1u) { mine = (k < 3u) == (b % 2u == 0u); } else if (l == 2u) { mine = k == b % 6u || k == (b + 3u) % 6u; }
    return max(select(0., .75, mine) * smoothstep(.0, .03, since()) * exp(-since() * 7.) * go(), 1.3 * smoothstep(0., .04, drop()) * smoothstep(1.3, .3, drop()));
}
@compute @workgroup_size(64) fn blaze(@builtin(global_invocation_id) id: vec3u) {
    let i = id.x; let dt = min(frame.motion.x, .04);
    if (i >= BITS || dt <= 0.) { return; }
    seed = pcg(i ^ (bitcast<u32>(frame.time) * 31u));
    var b = bits[i]; let n = i % 64u; let t = frame.time;
    if (b.life.y == 0.) { b.life = vec4f(0., .02 + rnd() * .9, 3., 0.); b.move_ = vec4f(-900., 0., 0., 0.); }
    b.life.x += dt;
    if (n >= 48u && n < 60u && drop() < .25 && (b.life.z != 5. || b.life.x > 1.)) { // paper falls out of the big wreath and from both sides
        let k = i / 64u % 3u; let a = rnd() * TAU; let v = 380. * sqrt(rnd());
        b.move_ = vec4f(837. + cos(a) * 270., 120. + sin(a) * 45., cos(a) * v, sin(a) * v * .5 - 160. * rnd());
        if (k > 0u) { let side = select(-1., 1., k == 1u); let fan = .15 + .95 * rnd(); let w = 260. + 1150. * sqrt(rnd()) * (.4 + .6 * rnd()); b.move_ = vec4f(837. + side * 640., 470., -side * sin(fan) * w, -cos(fan) * w); }
        b.life = vec4f(0., 4. + 4. * rnd(), 5., rnd());
    }
    if (b.life.x >= b.life.y) {
        b.life = vec4f(rnd() * dt, .03 + .05 * rnd(), 3., rnd()); b.move_.x = -900.;
        if (n < 36u) { // drops jump out of the mugs
            let k = n / 6u; let f = prost(k); let m = mug(k);
            if (f > .06 && rnd() < .08 + .45 * f) {
                let a = (rnd() + rnd() - 1.) * .55; let v = (90. + 420. * rnd() * rnd()) * sqrt(f) * 1.15;
                b.move_ = vec4f(m.x + (rnd() - .5) * m.y * 1.7, m.z + 6. * rnd(), sin(a) * v, -cos(a) * v); b.life = vec4f(0., .12 + cos(a) * v / 720. * (1.5 + .7 * rnd()), 1., rnd());
            }
        } else if (n < 48u) { if (rnd() < .12) { // dust in the warm light
            b.move_ = vec4f(rnd() * PIC.x, 200. + 600. * rnd(), 0., 0.); b.life = vec4f(0., 3. + 5. * rnd(), 2., rnd()); } else { b.life.y = 1. + 2. * rnd(); }
        }
    } else if (b.life.z != 3.) {
        var v = b.move_.zw; let p = b.move_.xy;
        if (b.life.z == 1.) { v += vec2f(0., 720.) * dt; }
        else if (b.life.z == 5.) { let w = b.life.w * 40.; v += (vec2f(60. * sin(t * (2. + b.life.w * 3.) + w), 85. + 35. * sin(t * 5. + w * 3.)) - v) * dt * (1.1 + 2.6 * fract(b.life.w * 17.3)); }
        else { let at = p / 90. + vec2f(t * .2, 0.); v += (vec2f(noise(at) - .5, noise(at + 9.) - .55) * 60. - v) * dt; }
        b.move_ = vec4f(p + v * dt, v);
    }
    bits[i] = b;
}
struct Hot { @builtin(position) pos: vec4f, @location(0) local: vec2f, @location(1) heat: vec4f }
@vertex fn bit_vertex(@builtin(vertex_index) v: u32, @builtin(instance_index) i: u32) -> Hot {
    var quad = array<u32, 6>(0u, 1u, 2u, 2u, 1u, 3u);
    let n = quad[v];
    let b = bits_read[i];
    var out: Hot;
    out.pos = vec4f(2., 2., 0., 1.);
    if (b.life.z == 3. || b.move_.x < -800.) { return out; }
    let corner = vec2f(select(-1., 1., (n & 1u) == 1u), select(-1., 1., n >= 2u));
    let old = clamp(b.life.x / b.life.y, 0., 1.);
    let speed = length(b.move_.zw);
    let axis = select(vec2f(0., -1.), b.move_.zw / max(speed, 1e-3), speed > 1.);
    var wide = 0.; var long = 0.;
    if (b.life.z == 1.) {
        wide = .8 + 1.9 * b.life.w * b.life.w; long = wide + speed * .006;
        out.heat = vec4f(0., pow(1. - old, .5) * (.35 + .5 * b.life.w), 0., 0.);
    } else if (b.life.z == 5.) {
        let turn_ = sin(frame.time * (6. + 9. * b.life.w) + b.life.w * 50.);
        wide = .8 + 2.2 * abs(turn_); long = 2.3 + 1.2 * b.life.w;
        let v = 1.7 * (.15 + .9 * turn_ * turn_) * smoothstep(1., .85, old) * (.45 + .8 * kick() + .5 * boom(.8));
        let kind = u32(b.life.w * 299.) % 3u;
        out.heat = vec4f(0., v * f32(kind == 0u) * .7, v * f32(kind == 1u) * 1.3, v * f32(kind == 2u) * 1.3);
    } else {
        wide = .75 + .5 * b.life.w; long = wide + speed * .01;
        out.heat = vec4f(0., sin(old * PI) * (.35 + .65 * noise(vec2f(frame.time * 3., f32(i)))) * .8, 0., 0.);
    }
    let p = b.move_.xy + axis * corner.y * long * 2. + vec2f(-axis.y, axis.x) * corner.x * wide * 2.;
    out.pos = vec4f((p / PIC * 2. - 1.) * vec2f(1., -1.), 0., 1.);
    out.local = corner * 2.;
    return out;
}
@fragment fn bit_heat(s: Hot) -> @location(0) vec4f { return s.heat * (exp(-dot(s.local, s.local)) - .018); }

// --- the tent ---
fn window(q: vec2f, a: vec2f, b: vec2f, soft_: f32) -> f32 { let d = min(q - a, b - q); return smoothstep(0., soft_, d.x) * smoothstep(0., soft_, d.y); }
// The Ferris wheel turns, and its spokes are a big round display.
fn wheel(q: vec2f) -> vec3f {
    let o = (q - vec2f(171., 318.)) / vec2f(118., 122.); let r = length(o);
    if (r > 1.16) { return vec3f(0.); }
    let spin_ = trip() * .055; let a = (atan2(o.x, -o.y) / TAU + 1.) ; let l = look(); let s = since();
    let n = (a - spin_) * 24.; let at = floor(n + .5); let id = ((at % 24.) + 24.) % 24.;
    let off_ = (n - at) / 24. * TAU * r * 120.; // distance from the spoke in picture points
    let spoke = exp(-off_ * off_ * .9) * smoothstep(1.0, .97, r) * smoothstep(.03, .08, r);
    let ring = exp(-pow((r - 1.) * 120. / 1.5, 2.)) + .8 * exp(-pow((r - .90) * 120. / 1.2, 2.)) + .4 * exp(-pow((r - .52) * 120. / 1., 2.));
    // Cabins hang straight.
    let ca = (at / 24. + spin_) * TAU; let hang = o - vec2f(sin(ca), -cos(ca)) * 1.045 - vec2f(0., .03);
    let cabin = smoothstep(1.25, .8, length(hang * vec2f(118., 122.) / vec2f(5.2, 5.6)));
    var v = 0.; var tint = .5 + .5 * sin(id / 24. * TAU * 2.);
    if (l == 0u) { v = .15 + 1.6 * exp(-pow((r - s * 2.6) / .16, 2.)) * exp(-s) + .5 * kick(); tint = r; }
    else if (l == 1u) { let e = level(abs(id / 12. - 1.) * .9); v = .06 + 1.5 * smoothstep(.03, -.03, r - .12 - e * .95); tint = r; }
    else if (l == 2u) { v = .10 + 1.5 * f32((u32(id) / 3u + tick(2u)) % 2u == 0u) * exp(-after(2u) * .7); tint = f32((u32(id) / 3u) % 2u); }
    else { v = .10 + 1.4 * smoothstep(.55, .95, sin((r * 1.4 - id / 8.) * TAU - trip() * 3.)); tint = fract(r * 1.4 - trip() * .3); }
    v = mix(.30 + .45 * level(r * .8), v, go()) + 1.4 * boom(1.);
    let c = mix(duo(false), duo(true), tint) + vec3f(.10, .10, .12);
    let hub = exp(-r * r * 260.) * 1.4;
    return c * v * (spoke * 1.25 + ring * .9 + hub) + (c * v * .5 + vec3f(.10, .09, .12)) * cabin + c * v * .045 * smoothstep(1.02, .9, r);
}
// How things are lit: a ring from the stage on the beat, the two halves in turn, a run of columns, or the notes.
fn wash(k: u32, q: vec2f) -> f32 {
    let r = length((q - vec2f(829., 330.)) * vec2f(1., 1.)) / 760.;
    let s = since(); let b = beats();
    let shock = 2.0 * exp(-pow((r - drop() * 1.1) / .16, 2.)) * smoothstep(1.6, .8, drop());
    if (k == 0u) { return 1.7 * exp(-pow((r - s * 2.8) / .22, 2.)) * smoothstep(0., .03, s) * exp(-s * 1.2) + shock; }
    if (k == 1u) { let mine = (q.x > 837.) == (b % 2u == 0u); return select(.03, 1.4 * exp(-s * 4.0), mine) + shock; }
    if (k == 2u) { let n = floor(abs(q.x - 837.) / 82.); let h = (u32(n) + 8u * 64u - tick(4u) % 8u) % 4u; return select(.03, 1.6 * exp(-after(4u) * 1.3), h == 0u) + shock; }
    // The notes climb the walls.
    let x = abs(q.x - 837.) / 700.; let up = (570. - q.y) / 420.; let v = level(clamp(x, 0., 1.) * .9);
    return 1.5 * smoothstep(.08, -.10, up - v * 1.05) * (.4 + .9 * kick()) + shock;
}

// Foam rises on the beat, hearts beat, and the band plays by itself.
fn alive(q0: vec2f) -> vec2f {
    var q = q0;
    if (q.y > 600. && q.y < 710.) {
        for (var i = 0u; i < 6u; i++) {
            let m = mug(i); let o = abs(q.x - m.x) - m.y;
            if (o > 5. || q.y > m.w || q.y < m.z - 26.) { continue; }
            let k = 1. - (.20 * kick() + .12 * bass() * go() + .28 * boom(.35)) * smoothstep(5., 0., o);
            q.y = m.w - (m.w - q.y) * k; break;
        }
    }
    if (q.y > 735. && q.y < 885.) {
        for (var i = 0u; i < 4u; i++) {
            let c = select(select(select(vec3f(1538., 820., 56.), vec3f(1480., 790., 46.), i == 2u), vec3f(299., 792., 44.), i == 1u), vec3f(212., 787., 52.), i == 0u);
            let o = q - c.xy; let r = length(o); if (r > c.z) { continue; }
            let two = smoothstep(0., .04, since()) * exp(-since() * 9.) + .6 * smoothstep(.16, .20, since()) * exp(-max(since() - .18, 0.) * 9.);
            q = c.xy + o * (1. - .10 * two * smoothstep(c.z, c.z * .72, r)); break;
        }
    }
    if (q.y > 470. && q.y < 562. && abs(q.x - 846.) < 205.) {
        let a = q - vec2f(1016., 515.); // accordion
        if (abs(a.x) < 40. && abs(a.y) < 30.) { q.x -= a.x * (.17 * sin(trip() * 2.4) - .05) * smoothstep(40., 25., abs(a.x)) * smoothstep(30., 22., abs(a.y)); }
        let d = q - vec2f(846., 538.); let r = length(d); // bass drum
        if (r < 32.) { q = vec2f(846., 538.) + d * (1. - .14 * kick() * smoothstep(32., 20., r)); }
        let u = q - vec2f(675., 495.); let s = length(u * vec2f(1., .8)); // bell of the tuba
        if (s < 34.) { q = vec2f(675., 495.) + u * (1. - .16 * level(.05) * (.4 + kick()) * smoothstep(34., 16., s)); }
        if (abs(q.x - 950.) < 22.) { q.y += 5. * sin(trip() * 3. + step(950., q.x) * 2.) * smoothstep(22., 14., abs(q.x - 950.)) * smoothstep(470., 482., q.y) * smoothstep(545., 520., q.y); } // trombones
    }
    if (q.y < 420.) { q += vec2f(0., 1.8) * sin(q.x * .012 + frame.time * .8) * sin(q.y * .02 + frame.time * .5); } // a light draught in the roof
    return q;
}
// Notes fly out of the instruments.
fn notes(q: vec2f) -> vec3f {
    if (q.y > 540. || q.y < 190. || abs(q.x - 837.) > 330.) { return vec3f(0.); }
    var c = vec3f(0.);
    for (var i = 0; i < 9; i++) {
        let f = f32(i); let life = trip() * .085 + f / 9.; let age = fract(life); let h = hash(vec2f(f, floor(life)));
        let from_ = select(select(select(1016., 951., i % 4 == 2), 846., i % 4 == 1), 675., i % 4 == 0);
        let p = vec2f(from_ + (h - .5) * 210. * age + 14. * sin(age * 9. + h * 20.), 480. - 255. * age);
        let z = 7. + 8. * age; var o = (q - p) / z; if (abs(o.x) > 2.2 || abs(o.y) > 3.6) { continue; }
        o = turn(o, .22 * sin(age * 12. + f));
        let two = h > .5;
        var m = smoothstep(1.12, .85, length(turn(o - vec2f(-.6, 1.4), .45) * vec2f(1.15, 1.7)));
        m = max(m, smoothstep(.20, .08, abs(o.x - .17)) * step(-2.2, o.y) * step(o.y, 1.4));
        if (two) { m = max(m, smoothstep(1.12, .85, length(turn(o - vec2f(1.2, 1.1), .45) * vec2f(1.15, 1.7)))); m = max(m, smoothstep(.20, .08, abs(o.x - 1.96)) * step(-2.5, o.y) * step(o.y, 1.1)); m = max(m, smoothstep(.36, .22, abs(o.y + 2.05 + (o.x - .17) * .17)) * step(.1, o.x) * step(o.x, 2.03)); }
        else { m = max(m, smoothstep(.26, .10, abs(o.y + 2.0 - (o.x - .17) * 1.1)) * step(.1, o.x) * step(o.x, 1.1)); }
        c += mix(mix(duo(false), duo(true), step(.5, fract(h * 7.))), CREAM, .35) * m * smoothstep(0., .08, age) * smoothstep(1., .7, age) * (.35 + 1.0 * now() + .5 * kick());
    }
    return c;
}
// Beer in the mugs: light from below, and strings of bubbles.
fn beer(q: vec2f, on: vec3f, off: vec3f) -> vec3f {
    let g = go(); var v = .55 + .35 * now() + .45 * kick() + .7 * boom(.8); var bub = 0.; var foam = 0.;
    for (var i = 0u; i < 6u; i++) {
        let m = mug(i); if (abs(q.x - m.x) > m.y || q.y < m.z - 16. || q.y > 800.) { continue; }
        foam = smoothstep(m.w + 2., m.w - 2., q.y);
        let e = level(f32(i) / 6.); v += (.9 * e * e + .6 * prost(i)) * g;
        let p = vec2f((q.x - m.x) / 6.5, q.y / 15. + frame.time * (2.4 + 1.5 * now())); let col = floor(p.x); let h = hash(vec2f(col, f32(i)));
        let y = p.y + h * 9.; let o = vec2f((fract(p.x) - .5 - .22 * sin(y * 2. + h * 9.)) * 6.5, (fract(y) - .5) * 15.);
        bub = exp(-dot(o, o) / 1.7) * step(.35, hash(vec2f(col, floor(y)))) * (1. - foam);
        break;
    }
    let gold = on * vec3f(1.25, 1.0, .55);
    return gold * v * mix(1.25, .80, foam) + off * .15 + BEER * dot(on, vec3f(.5, .4, .1)) * bass() * 1.1 * (1. - foam) + CREAM * bub * (.35 + .5 * kick());
}
fn show(q0: vec2f) -> vec3f {
    let q = alive(q0);
    let on = pic(lit, q); let off = pic(dark, q); let white = pic(accent, q);
    let who = textureSampleLevel(stage, linear, q / PIC, 0.).rgb;
    let what = textureSampleLevel(parts, linear, q / PIC, 0.).rgb;
    let there = textureSampleLevel(ids, linear, q / PIC, 0.).rg;
    let t = frame.time; let x = abs(q.x - 837.); let g = go(); let l = look();
    let more = max(on - off * .5, vec3f(0.)); let tone = dot(white, vec3f(.3, .55, .15));
    let one = duo(false); let two = duo(true);
    let rest = clamp(1. - who.r - who.g - who.b - what.r - what.g - what.b - there.r - there.g, 0., 1.);
    let own = noise(vec2f(t * 3., floor(q.x / 60.) * 7. + floor(q.y / 90.) * 13.)) - .5;
    let bulb = smoothstep(.30, .62, dot(on, vec3f(.4, .45, .15)));
    let wood = vec3f(1., .50, .22);
    var c = vec3f(0.);
    if (rest > .01) { // beams, garlands, tables, barrels
        // The bulbs run from the stage to the front, four steps to a beat.
        let n = u32(floor(sqrt(max(x - 330., 0.)) * .82) + 64.);
        let run = mix(.85, .30 + 1.7 * exp(-after(4u) * .7) * f32((n + 1024u - tick(4u) % 1024u) % 3u == 0u), g) + 1.1 * boom(1.);
        c = more * mix(.42 + .22 * now() + .22 * kick() + .16 * own, run, bulb) + off * (.12 + .10 * now());
        c += tone * (wood * (.07 + .10 * now()) + mix(one, two, smoothstep(350., 800., x)) * (.05 + .42 * wash(l, q) * g + .8 * boom(1.)));
        let dye = off / max(max(off.r, max(off.g, off.b)), .01); c += off * dye * step(600., q.y) * (.5 * kick() * g + .8 * boom(1.2));
    }
    if (what.g > .01) { // blue and white cloth, light rolls over it
        let dye = off / max(max(off.r, max(off.g, off.b)), .006); let cloth = mix(vec3f(1., .86, .70), vec3f(.02, .16, .95), smoothstep(.15, .5, dye.b - dye.r));
        let o = q - vec2f(837., 330.); let ray_ = u32(floor(atan2(o.x, -o.y) * 5. + 64.));
        var v = .8 * wash(l, q);
        if (l == 1u) { v = .10 + 1.1 * exp(-after(2u) * 1.1) * f32((ray_ + tick(2u)) % 3u == 0u); }
        else if (l == 2u) { v = .15 + 1.2 * pow(.5 + .5 * cos(length(o) * .028 - trip() * 3.), 3.); }
        else if (l == 3u) { v = .12 + 1.4 * level(abs(o.x) / 760.) * (.5 + .6 * kick()); }
        v = mix(.30 + .35 * now(), v + .16, g) + .9 * boom(.9);
        let tint = mix(mix(one, two, .5 + .5 * sin(length(o) * .012 - trip() * .8)), vec3f(1., .72, .45), .42);
        c += (cloth * tone * (vec3f(1., .72, .45) * .16 + tint * v) * .85 + on * (.10 + .10 * now())) * what.g;
    }
    if (what.b > .01) { // the fairground outside
        let id = floor(q / 9.); let hh = hash(id);
        c += (wheel(vec2f(171., 318.) + (q - vec2f(838., 432.)) * 1.62) * 1.5 + mix(one, two, .5) * exp((q.y - 432.) / 45.) * (.05 + .20 * now() + .3 * kick())
            + vec3f(1., .8, .6) * step(.93, hh) * exp(-dot(fract(q / 9.) - .5, fract(q / 9.) - .5) * 40.) * .25) * what.b;
    }
    if (who.r > .01) { // hop wreaths: their bulbs run round
        let cy = select(select(326., 262., q.y < 300.), 135., q.y < 215.); let size_ = select(select(vec2f(66., 12.), vec2f(128., 20.), q.y < 300.), vec2f(270., 48.), q.y < 215.);
        let a = atan2((q.y - cy) / size_.y, (q.x - 837.) / size_.x) / TAU + .5;
        let run = mix(.85, .25 + 1.8 * pow(.5 + .5 * cos((a * 4. - trip() * .8) * TAU), 5.) + .5 * kick(), g) + 1.1 * boom(1.);
        c += (more * mix(.42 + .3 * now() + .3 * kick(), run, bulb) + off * .2 + tone * (vec3f(.5, .8, .15) * (.05 + .12 * now() + .35 * kick() * g) + one * .5 * boom(1.))) * who.r;
    }
    if (there.g > .01 || who.g > .01) { // the stage
        let hood = tone * mix(one, two, smoothstep(40., 220., x)) * (.10 + .15 * now() + .55 * kick() * g + 1. * boom(1.));
        var s = on * .22 + hood * .9;
        for (var i = 0; i < 8; i++) { // lamps in the truss
            let px = select(select(select(886. + 41. * f32(i - 4), 1012. + 51. * f32(i - 6), i > 5), 750. + 46. * f32(i - 1), i < 4), 675., i == 0);
            let o = q - vec2f(px, 447.); let e = level(f32(i) / 8.);
            let v = mix(.35 + .4 * e, select(.15, 1.2, (u32(i) + tick(2u)) % 2u == 0u) * (.4 + kick()) + .5 * e, g) + boom(1.);
            s += select(one, two, i % 2 == 1) * (ray(o, PI + .22 * sin(trip() * .7 + f32(i)), 2.4, .15) * .34 + exp(-dot(o, o) / 26.) * 1.5) * v;
        }
        // Every instrument shines with its own part of the music.
        var e = level(.55) ; if (q.x < 710.) { e = level(.04) * (.5 + .7 * kick()); } else if (q.x < 910.) { e = .3 + 1.2 * kick(); } else if (q.x > 990.) { e = level(.75); }
        s = mix(s, on * (.75 + 1.7 * e) + tone * GOLD * .35 * e + hood * .3, who.g);
        c += s * max(there.g, who.g);
    }
    if (there.r > .01) { // the cloth in front of the stage is the spectrum
        let dye = smoothstep(.0, .08, off.b - off.r); let e = level(clamp(floor(x / 11.2) * 11.2 / 224., 0., 1.) * .92); let up = (622. - q.y) / 50.;
        let v = mix(.35, .12 + 1.3 * smoothstep(.06, -.06, up - e * 1.1), .35 + .65 * g) + .5 * kick() * g + 1. * boom(1.);
        c += (mix(vec3f(1., .82, .6), BLUE * 1.2, dye) * tone * v * 1.3 + mix(one, two, up) * tone * v * .35 + on * .12) * there.r;
    }
    if (who.b > .01) { c += beer(q, on, off) * who.b; }
    // Beer runs out of the taps.
    let s = select(vec4f(1549., 645., 655., 1.), vec4f(107., 624., 648., 1.), q.x < 837.);
    if (abs(q.x - s.x) < 5. && q.y > s.y && q.y < s.z) { c = mix(c, BEER * (.9 + .5 * noise(vec2f(q.x, q.y * .25 - t * 22.))) + .12, smoothstep(3.6, 2.2, abs(q.x - s.x)) * smoothstep(.2, .5, now())); }
    return c;
}
// --- light in the haze ---
fn ray(o: vec2f, a: f32, w0: f32, open: f32) -> f32 { // a cone of light from the origin, a is the angle from straight up
    let d = vec2f(sin(a), -cos(a));
    let far = dot(o, d);
    if (far <= 0.) { return 0.; }
    let g = (o.x * d.y - o.y * d.x) / (w0 + open * far);
    if (abs(g) > 2.2) { return 0.; }
    return (exp(-g * g * 1.6) * .45 + exp(-g * g * 9.) * .75) * smoothstep(0., 10., far) * w0 / (w0 + open * far * .55);
}

// Four theatre lamps on the beams follow the dance floor, in warm soft cones.
fn spots(q: vec2f) -> vec3f {
    var c = vec3f(0.); let g = go();
    for (var i = 0u; i < 4u; i++) {
        let side = select(1., -1., i < 2u); let low = i % 2u == 1u; let p = vec2f(837. + side * select(533., 440., low), select(143., 281., low));
        let o = q - p; let n = beats() / 2u; let e = smoothstep(0., .5, since() + select(state(30u), 0., beats() % 2u == 0u));
        let a0 = hash(vec2f(f32(i), f32((n + 255u) % 256u))); let a1 = hash(vec2f(f32(i), f32(n % 256u)));
        let a = PI + side * mix(.62 + .25 * sin(trip() * .4 + f32(i) * 2.), .25 + .75 * mix(a0, a1, e), g);
        let v = mix(.35, .45 + .7 * kick(), g) + .8 * boom(1.);
        c += mix(select(duo(false), duo(true), low), vec3f(1., .70, .40), .45) * (ray(o, a, 11., .13) * .30 + exp(-dot(o, o) / 160.) * .8) * v;
    }
    return c * (.45 + .8 * fbm(q * .006 + vec2f(frame.time * .08, -frame.time * .04))) * smoothstep(860., 640., q.y);
}
fn mirror(q: vec2f) -> vec3f { let g = textureSampleLevel(glow2, linear, q / PIC, 0.).rgb / 5.; return g * smoothstep(-.02, .30, max(g.r, max(g.g, g.b))) * 1.25; } // the picture before this one, softened
fn dance_floor(q: vec2f) -> vec3f { // polished planks
    let off = pic(dark, q); let on = pic(lit, q); let deep = q.y - FOOT; let x = q.x - 837.; let g = go();
    let torn = noise(vec2f(q.x * .035, q.y * .22 / (1. + deep * .008))) - .5; let fine = noise(vec2f(q.x * .15, q.y * .45)) - .5;
    var c = off * .10 + on * (.13 + .12 * now());
    // Bavarian diamonds of light travel over the floor.
    let z = 300. / max(q.y - 520., 60.); let p = vec2f(x / 420. * z, z * 1.0 + trip() * .16);
    let d = vec2f(p.x * 1.5 + p.y, p.x * 1.5 - p.y) * 1.5; let id = floor(d); let m = abs(fract(d) - .5);
    let mine = (i32(id.x) + i32(id.y)) % 2 == 0; let edge = smoothstep(.5, .44, max(m.x, m.y)); let wood = off * 11.;
    let r = length(vec2f(x / 420. * z, z - 3.6)); let s = since();
    var v = .16 + .30 * now(); if (look() % 2u == 1u) { v += .9 * g * exp(-after(2u) * 1.2) * step(.55, hash(id + f32(tick(2u) % 128u))); } else { v += g * (1.1 * exp(-pow((r - s * 3.4) / .35, 2.)) * exp(-s * 1.2) + .35 * kick()); }
    v += 1.6 * boom(1.);
    c += wood * select(vec3f(1., .74, .46) * .30, duo(true) * 1.0, mine) * v * edge * .55 * smoothstep(0., 40., deep);
    c += wood * duo(false) * .30 * v * f32(!mine) * edge * .5;
    var k = vec3f(0.);
    let look_ = vec2f(q.x + (torn * 16. + fine * 7.) * (.4 + deep * .006), FOOT - 6. - deep * 1.55 + fine * (10. + deep * .08) + torn * 16.);
    for (var i = -2; i <= 2; i++) { k += mirror(vec2f(look_.x, min(look_.y + f32(i) * (10. + deep * .10), FOOT - 8.))) * (3. - abs(f32(i))); }
    return c + k / 9. * vec3f(1., .82, .62) * (.35 + 7. * dot(off, vec3f(.33))) * .75 * mix(1.2, .30, smoothstep(0., 280., deep)) * smoothstep(-4., 10., deep);
}

// --- Prosit! The whole wall is a mug that fills up and is emptied again. ---
fn surface() -> f32 { // height of the beer in the picture; far below when there is none
    let d = drop(); if (d > 7.) { return 1200.; }
    let up = 1. - pow(1. - clamp(d / 1.25, 0., 1.), 3.); let down = smoothstep(2.3, 6.6, d);
    return mix(1010., 205., up) + (1040. - 205.) * down * down * (3. - 2. * down) * step(1.25, d) + 0.;
}
fn froth(p: vec2f) -> f32 { // bubbles of the foam, big and small
    var v = 0.;
    for (var j = 0; j < 2; j++) {
        let s = select(17., 7., j == 1); let u = p / s + f32(j) * 5.3; let id = floor(u); var near = 9.; var far = 9.;
        for (var y = -1; y <= 1; y++) { for (var x = -1; x <= 1; x++) {
            let c = vec2f(f32(x), f32(y)); let e = pcg(u32(i32(id.x + c.x) + 4096) * 7919u + u32(i32(id.y + c.y) + 4096) * 104729u);
            let r = length(c + vec2f(f32(e & 1023u), f32((e >> 10u) & 1023u)) / 1023. - fract(u));
            if (r < near) { far = near; near = r; } else { far = min(far, r); }
        } }
        v += (.45 + .55 * smoothstep(.0, .45, far - near)) * (1. - .40 * near) * select(.55, .45, j == 1);
    }
    return v;
}
fn prosit(q: vec2f, c0: vec3f) -> vec3f {
    let h0 = surface(); if (h0 > 1100.) { return c0; }
    var c = c0; let t = frame.time; let slosh = exp(-max(drop() - .6, 0.) * .7);
    let h = h0 + (13. * sin(q.x * .0062 + t * 2.6) + 7. * sin(q.x * .013 - t * 3.7)) * slosh + 2. * sin(q.x * .05 + t * 2.);
    let thick = 62. * smoothstep(0., .8, drop()) * mix(1., .45, smoothstep(3., 6.5, drop()));
    let top = h - thick * (.78 + .30 * noise(vec2f(q.x * .021, 4.)) + .16 * noise(vec2f(q.x * .07, t * .3)));
    if (q.y > h - 3.) { // in the beer
        let deep = (q.y - h) / 700.; var bub = 0.;
        for (var i = 0; i < 3; i++) {
            let size_ = select(select(21., 38., i == 1), 74., i == 2); let p = vec2f(q.x / size_ + f32(i) * 7.3, q.y / size_ + t * (150. + 60. * f32(i)) / size_);
            let id = floor(p); let e = hash(id + f32(i) * 50.); if (e < .55) { continue; }
            let o = fract(p) - .5 - .28 * vec2f(sin(t * 3. + e * 50.) * .6, fract(e * 31.) - .5); let r = length(o); let big = .07 + .11 * fract(e * 13.);
            bub += (smoothstep(.035, .0, abs(r - big)) * .8 + smoothstep(big * .6, 0., length(o + big * .35)) * .9) * (.6 + .4 * f32(i == 0));
        }
        let shine = .5 + .5 * sin(q.x * .008 + 2. * fbm(q * .004 + vec2f(0., t * .3)) * 3. + t * .4);
        let gold = mix(vec3f(1., .50, .05), vec3f(.62, .17, .008), smoothstep(0., .85, deep)) * mix(.42, .12, clamp(deep, 0., 1.)) * (.45 + .9 * shine * shine + .35 * kick());
        c = mix(c, min(c, vec3f(1.6)) * vec3f(.72, .42, .10) + gold + vec3f(1., .72, .32) * bub * (.40 + .4 * kick()), smoothstep(h - 3., h + 3., q.y));
    }
    let foam = smoothstep(top - 2., top + 3., q.y) * smoothstep(h + 7. * noise(vec2f(q.x * .10, t * .5)) + 3., h - 4., q.y);
    // What sticks to the glass when the beer sinks.
    let lace = smoothstep(.52, .70, fbm(q * vec2f(.011, .017) + 3.)) * smoothstep(1.6, 2.6, drop()) * smoothstep(6.9, 4.2, drop()) * smoothstep(195., 240., q.y) * step(q.y, top) * .28;
    let f = max(foam, lace);
    if (f > .01) {
        let b = froth(q + vec2f(0., h * -.6)); let light = .5 + .5 * clamp((h - q.y) / max(thick, 1.), 0., 1.);
        c = mix(c, vec3f(1., .90, .72) * (.42 + .62 * b) * light * (.85 + .25 * kick()) + mix(duo(false), duo(true), smoothstep(200., 1450., q.x)) * .05, f * .96);
    }
    return c;
}
@fragment fn draw(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let q = at.xy / frame.size * PIC;
    let what = textureSampleLevel(parts, linear, q / PIC, 0.);
    var c = vec3f(0.);
    if (what.r < .99) { c = show(q); }
    if (what.r > .01) { c = mix(c, dance_floor(q), what.r); }
    let who = textureSampleLevel(stage, linear, q / PIC, 0.).rgb;
    c += spots(q) * (1.15 + .75 * go()) * (1. - .8 * who.b) + notes(q) * 1.3;
    let bits_ = textureSampleLevel(fire, linear, q / PIC, 0.);
    c += vec3f(1., .62, .24) * bits_.g * 1.3 + (mix(duo(false), CREAM, .25)) * bits_.b + CREAM * .8 * bits_.a;
    let hush = master();
    c = c * hush + (1. - hush) * pic(lit, q) * who.b * vec3f(1.6, 1.1, .5); // only the beer shines when the tent holds its breath
    c = prosit(q, c);
    let gray = dot(c, vec3f(.3, .5, .2));
    c = max(mix(vec3f(gray), c, 1.16), vec3f(0.)) * (1.02 - .18 * boom(.9) - .08 * kick() * go());
    return vec4f(c, 1.);
}
