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


// A terrace by the bay of Rio, ready for the party. The place is three pictures: warm lamps on, all lamps off,
// and only the white accent lamps, which get their colors here. Fireworks, bay, beams and the light on the waves
// of the pavement are computed.
struct Shell { at: vec2f, start: vec2f, clock: f32, phase: f32, kind: f32, seed: f32, size: f32, life: f32, a: f32, b: f32, color: vec4f, tail: vec4f } // phase: 0 none, 1 climbs, 2 has burst
@group(1) @binding(10) var lit: texture_2d<f32>;
@group(1) @binding(11) var dark: texture_2d<f32>;
@group(1) @binding(12) var accent: texture_2d<f32>;
@group(1) @binding(13) var parts: texture_2d<f32>; // everything behind the terrace, pavement, kind: 1 sky, 2 bay, 3 near, 4 land
@group(1) @binding(14) var bulbs: texture_2d<f32>; // number of the bulb, its string, sky
@group(1) @binding(20) var<storage, read_write> shells: array<Shell, 11>;
@group(1) @binding(21) var<storage, read> shells_read: array<Shell, 11>;
@group(1) @binding(22) var fire: texture_2d<f32>;
const PIC = vec2f(1672., 941.);
const SHORE = 455.;
const GOLD = vec3f(1., .42, .07);
const PINK = vec3f(1., .02, .42);
const GREEN = vec3f(.02, .72, .10);
const YELLOW = vec3f(1., .52, .02);
const BLUE = vec3f(.02, .16, 1.);
const VIOLET = vec3f(.36, .03, 1.);
fn linear_of(c: vec3f) -> vec3f { return c * (c * (c * .305306 + .682171) + .012523); }
fn pic(t: texture_2d<f32>, q: vec2f) -> vec3f { return linear_of(textureSampleLevel(t, linear, q / PIC, 0.).rgb); }
fn hit(d: f32, fall: f32) -> f32 { return smoothstep(-.25, .25, d) * exp(-max(d, 0.) * fall); }

fn party(k: u32) -> vec3f { var c = array<vec3f, 5>(GREEN, YELLOW, BLUE, PINK, VIOLET); return c[k % 5u]; }
// How far the new colors have come; it has its own clock, so that the next beat does not cut it short.
fn change() -> f32 { return smoothstep(0., .9, state(29u)); }
// Two party colors at a time, other two every sixteen beats.
fn duo_of(k: u32, second: bool) -> vec3f {
    var a = array<vec3f, 8>(GREEN, YELLOW, PINK, BLUE, YELLOW, PINK, VIOLET, GREEN);
    return a[(k % 4u) * 2u + select(0u, 1u, second)];
}
fn duo(second: bool) -> vec3f { let k = beats() / 16u; return mix(duo_of(k + 3u, second), duo_of(k, second), change()); }

// --- fireworks ---
const SHELLS = 10u;
const SPARKS = 420u;
const PIECES = 10u; // of the tail of a spark
fn pcg(v: u32) -> u32 { let s = v * 747796405u + 2891336453u; let w = ((s >> ((s >> 28u) + 4u)) ^ s) * 277803737u; return (w >> 22u) ^ w; }
var<private> seed: u32;
fn rnd() -> f32 { seed = pcg(seed); return f32(seed >> 8u) / 16777216.; }
@compute @workgroup_size(1) fn launch() {
    let dt = min(frame.motion.x, .05);
    seed = pcg(bitcast<u32>(frame.time) ^ 77u);
    // The last one is the clock: seconds to the next launch, and the last beat it saw.
    var clock = shells[SHELLS];
    clock.clock -= dt;
    let beat = f32(beats());
    let struck = beat != clock.phase;
    clock.phase = beat;
    var room = 2; // so many may burst on one beat
    for (var i = 0u; i < SHELLS; i++) {
        var s = shells[i];
        if (s.phase == 1.) {
            s.clock += dt;
            if ((struck && s.clock > .75 && room > 0) || s.clock > 1.9) { s.phase = 2.; s.clock = 0.; room--; }
        } else if (s.phase == 2.) {
            s.clock += dt;
            if (s.clock > s.life + .6) { s.phase = 0.; }
        } else if (clock.clock <= 0.) {
            clock.clock = mix(2.4, .36, smoothstep(.15, .8, now())) * (.7 + .6 * rnd());
            let k = beats() / 16u;
            s.phase = 1.; s.clock = 0.; s.seed = floor(rnd() * 60000.);
            s.kind = f32(u32(rnd() * 5.));
            s.size = mix(70., 142., rnd()) * mix(.8, 1.08, now());
            // Not in the same place twice in a row.
            clock.a = fract(clock.a + .382 + .2 * rnd());
            s.at = vec2f(mix(520., 1165., clock.a), mix(112., 250., rnd() * rnd()) + s.size * .25);
            s.start = vec2f(mix(842., s.at.x, .75), SHORE + 8.);
            s.life = select(2.1, 3.3, s.kind == 0.) + .4 * rnd();
            s.color = vec4f(party(u32(rnd() * 5.)), 1.);
            s.tail = vec4f(select(party(u32(rnd() * 5.)), GOLD, rnd() < .5), 1.);
            if (s.kind == 0. || s.kind == 4.) { s.color = vec4f(GOLD * 1.1, 1.); s.tail = s.color; }
        }
        shells[i] = s;
    }
    shells[SHELLS] = clock;
}
fn climb(s: Shell, t: f32) -> vec2f { // slower and slower, up to the place where it bursts
    let u = 1. - exp(-max(t, 0.) * 2.3);
    return mix(s.start, s.at, vec2f(u)) + vec2f(5. * sin(t * 9. + s.seed), 0.) * u * (1. - u);
}
struct Lit { @builtin(position) pos: vec4f, @location(0) local: vec2f, @location(1) len: f32, @location(2) light: vec3f }
@vertex fn spark_vertex(@builtin(vertex_index) v: u32, @builtin(instance_index) i: u32) -> Lit {
    var quad = array<u32, 6>(0u, 1u, 2u, 2u, 1u, 3u);
    let n = quad[v];
    var out: Lit;
    out.pos = vec4f(2., 2., 0., 1.);
    let s = shells_read[i / (SPARKS * PIECES)];
    let j = (i / PIECES) % SPARKS;
    let piece = f32(i % PIECES);
    if (s.phase == 0.) { return out; }
    seed = pcg(u32(s.seed) * 977u + j);
    let r1 = rnd(); let r2 = rnd(); let r3 = rnd(); let r4 = rnd();
    let t = s.clock;
    var from_: vec2f; var to: vec2f; var light = vec3f(0.); var wide = .75;
    if (s.phase == 1.) {
        // The climbing shell leaves glowing dust.
        if (piece > 0.) { return out; }
        let born = t - f32(j) / f32(SPARKS) * .55;
        if (born < 0.) { return out; }
        let age = t - born;
        to = climb(s, born) + vec2f((r1 - .5) * 26. * age, 30. * age * age + (r2 - .3) * 10. * age);
        from_ = to + vec2f(0., 1.5);
        light = GOLD * 1.1 * exp(-age * 7.) * (.4 + r3) * (1. - .6 * smoothstep(.5, 1.6, t));
        if (j < 3u) { light = vec3f(1., .7, .35) * 1.6 * (1. - .6 * smoothstep(.4, 1.6, t)); wide = 1.2; }
    } else {
        var many = SPARKS; var step_ = .028; var drag = 2.5; var fall = 34.;
        var up = r1 * 2. - 1.; let turn_ = r2 * TAU;
        var d = vec3f(sqrt(1. - up * up) * vec2f(cos(turn_), sin(turn_)), up);
        var fast = s.size * (.92 + .10 * r3);
        if (s.kind == 0.) { step_ = .075; drag = 1.9; fall = 42.; fast *= 1.2; many = 300u; }  // golden willow
        else if (s.kind == 1.) { step_ = .034; many = 340u; }                                 // peony
        else if (s.kind == 2.) { step_ = .040; if (j > 290u) { fast *= .45; } many = 400u;    // with a heart of the other color
        } else if (s.kind == 3.) { fast *= .55 + .5 * r4; step_ = .030; }             // full, of two colors
        else {                                                                       // palm: a few thick arms
            let arm = f32(j % 14u); let a = (arm + .5 * fract(s.seed * .13 + arm * .7)) / 14. * TAU;
            d = vec3f(cos(a), sin(a), 0.) * (.75 + .25 * fract(arm * .618)) + (vec3f(r1, r2, r3) - .5) * .09; step_ = .060; fall = 42.; fast = s.size * 1.1 * (.80 + .22 * r4); wide = .9;
        }
        if (j >= many) { return out; }
        let life = s.life * (.72 + .28 * r3);
        if (t > life) { return out; }
        let t1 = max(t - piece * step_, 0.); let t0 = max(t - (piece + 1.) * step_, 0.);
        if (t1 <= 0.) { return out; }
        let g1 = (1. - exp(-drag * t1)); let g0 = (1. - exp(-drag * t0));
        // Thrown out, held back by the air, then sinking with a little wind.
        to = s.at + d.xy * fast * g1 + vec2f(5. * t1, fall * (t1 - g1 / drag));
        from_ = s.at + d.xy * fast * g0 + vec2f(5. * t0, fall * (t0 - g0 / drag));
        let u = t / life;
        let hot = exp(-t * 5.);
        var color = mix(s.color.rgb, s.tail.rgb, smoothstep(.35, .6, u) * step(3.5, s.kind));
        if ((s.kind == 3. && (j & 1u) == 1u) || (s.kind == 2. && j > 290u)) { color = s.tail.rgb; }
        color = mix(color + .05, vec3f(1., .85, .65) * 1.3, hot * .8);
        let twinkle = mix(1., .25 + 1.5 * step(.5, fract(r4 * 9. + t * (9. + 8. * r1))), smoothstep(.45, .8, u));
        light = color * (1.25 + 1.8 * hot) * pow(1. - u, 1.2) * twinkle * pow(1. - piece / f32(PIECES), 1.3);
        if (piece == 0.) { light *= 1.7; }
        light *= .75 + .5 * abs(d.z);
    }
    let k = frame.size / PIC;
    let p = to * k; let q = from_ * k;
    let along = p - q; let len = length(along);
    let axis = select(vec2f(0., 1.), along / max(len, 1e-4), len > 1e-3);
    let px = max(wide * k.y, .65);
    let pad = px * 2.;
    let corner = vec2f(select(-1., 1., (n & 1u) == 1u), select(0., 1., n >= 2u));
    let local = vec2f(corner.x * pad, mix(-pad, len + pad, corner.y));
    let at = q + axis * local.y + vec2f(axis.y, -axis.x) * local.x;
    out.pos = vec4f((at / frame.size * 2. - 1.) * vec2f(1., -1.), 0., 1.);
    out.local = local / px; out.len = len / px; out.light = light * 1.8;
    return out;
}
@fragment fn spark_light(s: Lit) -> @location(0) vec4f {
    let y = s.local.y - clamp(s.local.y, 0., s.len);
    return vec4f(s.light * exp(-1.2 * (s.local.x * s.local.x + y * y)), 0.);
}
fn fire_at(q: vec2f) -> vec3f { let c = textureSampleLevel(fire, linear, q / PIC, 0.).rgb; return c / (1. + .22 * max(c.r, max(c.g, c.b))); }
fn blaze(s: Shell) -> f32 { return select(0., smoothstep(-.02, .22, s.clock) * (exp(-s.clock * 4.) * .6 + .55 * exp(-s.clock * 1.5)) * s.size / 100., s.phase == 2.); }
// The light of all bursts on a place that lies open to the sky.
fn glare() -> vec3f {
    var c = vec3f(0.);
    for (var i = 0; i < 10; i++) { let s = shells_read[i]; c += mix(s.color.rgb, s.tail.rgb, .3) * blaze(s); }
    return c / (1. + .5 * max(c.r, max(c.g, c.b)));
}
fn smoke(q: vec2f) -> vec3f { // left by the bursts, lit by them
    var c = vec3f(0.);
    let m = fbm(q * .016 + vec2f(-frame.time * .10, frame.time * .03));
    for (var i = 0; i < 10; i++) {
        let s = shells_read[i];
        if (s.phase != 2.) { continue; }
        let o = (q - s.at - vec2f(6., 9.) * s.clock) / (s.size * (.55 + .4 * (1. - exp(-s.clock * 2.))));
        c += mix(s.color.rgb, vec3f(1., .6, .3), .25) * exp(-dot(o, o)) * blaze(s) * .20;
    }
    return c * (.35 + 1.3 * smoothstep(.25, .8, m));
}

fn wind(q: vec2f) -> vec2f { // palms and ribbons move in the air from the bay
    if (q.y > 430.) { return q; }
    var tree = array<vec4f, 2>(vec4f(250., 135., 270., 1.), vec4f(374., 240., 165., .7));
    var move_ = vec2f(0.);
    let side = select(-1., 1., q.x > 833.);
    let p = vec2f(833. - abs(q.x - 833.), q.y);
    let roof = 262. + p.x * .28;
    for (var i = 0; i < 2; i++) {
        let o = (p - tree[i].xy) / tree[i].z;
        let r = length(o * vec2f(1., 1.25));
        let far = smoothstep(.12, .6, r) * smoothstep(1.15, .8, r) * smoothstep(.5, .1, o.y) * select(1., smoothstep(-50., -80., p.y - roof), p.x < 330.);
        let t = frame.time * (.75 + .14 * f32(i)) + side * 1.7 + f32(i) * 2.;
        move_ += far * tree[i].w * vec2f(2.6 * sin(t + o.y * 3.) + 1.4 * sin(t * 2.3 + o.x * 7.), 2.4 * sin(t * 1.3 + o.x * 4.) + 1.1 * sin(t * 3.1 + o.x * 11.));
    }
    let hang = smoothstep(10., 60., p.y - roof) * smoothstep(430., 400., p.y) * smoothstep(372., 340., p.x) * select(smoothstep(230., 260., p.x), 1., p.x > 245.);
    let hang2 = smoothstep(10., 60., p.y - roof) * smoothstep(425., 395., p.y) * smoothstep(66., 50., p.x);
    move_.x += max(hang, hang2) * (2.0 * sin(frame.time * 1.5 + p.x * .06) + 1.0 * sin(frame.time * 3.3 + p.x * .13));
    return q + move_;
}
fn sky(q: vec2f) -> vec3f {
    let t = frame.time;
    var c = pic(lit, q) * .8;
    if (q.y < 330.) {
        let id = floor(q / 14.); let h = hash(id);
        let p = (id + .2 + .6 * vec2f(hash(id + 4.), hash(id + 9.))) * 14.;
        c += vec3f(.8, .85, 1.) * step(.92, h) * exp(-dot(q - p, q - p) * 1.6) * (.20 + .18 * sin(t * (1. + 2. * hash(id + 2.)) + h * 90.)) * smoothstep(330., 180., q.y);
    }
    return c;
}
fn cable(u: f32) -> vec2f { return vec2f(mix(928., 1290., u), 305. + 150. * u - 39. * u * u); }
fn land(q: vec2f) -> vec3f {
    let t = frame.time;
    let on = pic(lit, q);
    let off = pic(dark, q);
    var v = .60 + .25 * now();
    if (q.y > 395.) {
        // The windows of the town follow the notes, the lamps of the beach run round the bay.
        let id = floor(q / vec2f(7., 8.));
        let street = smoothstep(434., 440., q.y);
        let l = level(clamp(abs(q.x - 842.) / 470., 0., 1.) * .9);
        v = mix(.40 + .2 * now() + .9 * l * step(.35, hash(id)), .55 + .3 * now() + .8 * pow(.5 + .5 * cos((q.x / 170. - trip() * .45) * TAU), 3.), street);
    } else { v *= mix(1., .75 + .5 * noise(vec2f(t * 1.4, 0.) + floor(q / 5.) * 3.7), smoothstep(.03, .12, on.r)); }
    var c = on * v + off * glare() * 1.3;
    // Christ on his mountain, in a quiet light.
    let o = q - vec2f(455., 268.);
    let statue = smoothstep(16., 12., length(o));
    c = mix(c, on * (.9 + .35 * bass()), statue);
    return c;
}
fn over_hills(q: vec2f) -> vec3f { // halo of the statue, and the two cable cars
    var c = vec3f(.62, .75, 1.) * exp(-length(q - vec2f(455., 266.)) / 15.) * (.10 + .16 * bass() + .06 * pulse());
    if (q.x > 915. && q.x < 1300. && q.y > 290. && q.y < 430.) {
        let u = .5 - .5 * cos(frame.time * .075 + 1.1);
        for (var i = 0; i < 2; i++) {
            let at = cable(select(.06 + .88 * u, .94 - .88 * u, i == 1)) + vec2f(0., 7.);
            let o = q - at;
            let box = max(abs(o.x) - 4.6, abs(o.y) - 2.6);
            let glass = smoothstep(.6, -.6, box) * (.45 + .55 * step(.22, abs(fract(o.x / 3.1) - .5) + .1));
            c += vec3f(1., .72, .36) * (glass * .7 + .10 * exp(-max(box, 0.) / 3.));
            c += vec3f(.10) * smoothstep(.8, .2, abs(o.x)) * step(-7., o.y) * step(o.y, -2.);
        }
    }
    return c;
}
fn bay(q: vec2f) -> vec3f {
    let t = frame.time;
    let on = pic(lit, q);
    let off = pic(dark, q);
    let deep = max(q.y - SHORE, 0.);
    let z = 60. / (deep + 6.);
    let w1 = noise(vec2f((q.x - 842.) * .05 * z + t * .3, z * 9. + t * 1.0));
    let w2 = noise(vec2f((q.x - 842.) * .13 * z - t * .5, z * 20. + t * 1.8));
    let wave_ = w1 * .6 + w2 * .4;
    var c = on * (.25 + 1.3 * wave_) * (.65 + .55 * now());
    // The sky stands on its head in the water, torn by the waves.
    let shift = vec2f((w1 - .5) * (10. + deep * .25), (w2 - .5) * (16. + deep * .5));
    var m = vec3f(0.);
    for (var i = -2; i <= 2; i++) { m += (fire_at(vec2f(q.x, SHORE - deep * 3.1) + shift + vec2f(f32(i) * 1.5, f32(i) * 5.)) + smoke(vec2f(q.x, SHORE - deep * 3.1) + shift) * .6) * (3. - abs(f32(i))); }
    c += m / 9. * smoothstep(.25, .75, wave_) * 1.5;
    c += glare() * .045 * smoothstep(.45, .8, wave_) + off * glare();
    return c;
}
fn beams(q: vec2f) -> vec3f {
    var from_ = array<vec2f, 4>(vec2f(664., 442.), vec2f(720., 441.), vec2f(974., 441.), vec2f(1026., 442.));
    let k = (beats() / 16u) % 4u;
    let s = since();
    let b = beats();
    let snap = smoothstep(0., .30, s);
    let full = smoothstep(.55, .85, now());
    var c = vec3f(0.);
    for (var i = 0; i < 4; i++) {
        let side = select(1., -1., i < 2);
        let inner = i == 1 || i == 2;
        let f = select(0., 1., inner);
        let o = q - from_[i];
        if (o.y > 0.) { continue; }
        var a = 0.;
        if (k == 0u) { a = side * (.55 - .24 * f + .22 * sin(trip() * .34 + f * 1.2)); }
        else if (k == 1u) { let odd = (b + u32(f)) % 2u == 0u; a = side * mix(select(.70, .10, odd), select(.10, .70, odd), snap); }
        else if (k == 2u) { a = .60 * sin(trip() * .40 + f32(i) * .8); }
        else { a = side * (.20 + .30 * f + .16 * sin(trip() * .5)); }
        let r = max(length(o), 1.);
        let angle = atan2(o.x, -o.y) - a;
        let color = party(b / 16u + u32(i) + 1u) * change() + party(b / 16u + u32(i)) * (1. - change());
        let v = (.38 + .75 * level(.06 + .28 * f) + .25 * pulse());
        let w = .050 + 3. / r;
        var body = (.40 * exp(-pow(angle / w, 2.) * 1.3) + .5 * exp(-pow(angle / w, 2.) * 7.)) * (1. - .5 * full);
        let step_ = .12;
        let n = clamp(round(angle / step_), -1., 1.);
        body += full * .6 * exp(-pow((angle - n * step_) / (.014 + 1.6 / r), 2.));
        c += color * body * v * exp(-r / 230.) * smoothstep(0., 16., r);
        c += (color + .3) * exp(-dot(o, o) / 60.) * v * 1.7;
    }
    let mist = .18 + 1.15 * fbm(q * vec2f(.006, .008) + vec2f(frame.time * .06, frame.time * .05));
    return c * mist * mix(.35, 1.0, now());
}
fn spots(q: vec2f) -> vec3f { // colored spots walk over the deck
    let z = 330. / max(q.y - 470., 40.);
    let p = vec2f((q.x - 842.) / 420. * z, z);
    var c = vec3f(0.);
    for (var i = 0; i < 5; i++) {
        let f = f32(i);
        let at = vec2f(.95 * sin(trip() * .31 + f * 1.9), 1.45 + .72 * cos(trip() * .25 + f * 2.6));
        c += duo(i % 2 == 0) * smoothstep(1., .30, length((p - at) * vec2f(1., .85)) / .32) * (.35 + .75 * level(f * .16));
    }
    return c * (.35 + .75 * now());
}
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
        if (h > .04 + .26 * now()) { continue; }
        let o = p - (id + .28 + .44 * vec2f(g, hash(id + 2.2))) * size;
        let w = turn(o, g * 40. + t * (.7 + 1.6 * g) * select(-1., 1., g > .5));
        let flip = cos(t * (2. + 3.5 * h * 3.) + g * 50.);
        let half_ = vec2f(3.6 + 1.9 * f, (2.0 + 1.1 * f) * max(abs(flip), .12));
        let e = max(abs(w.x + w.y * .25) - half_.x, abs(w.y) - half_.y);
        let m = smoothstep(.8, -.6, e);
        let shine = .16 + .60 * abs(flip) + 1.6 * pow(max(flip, 0.), 10.);
        let color = (party(u32(g * 97.)) * .8 + .06) * (1. + pow(max(flip, 0.), 6.)) * shine * (.45 + .55 * now() + .35 * pulse());
        c = vec4f(mix(c.rgb, color, m), max(c.a, m));
    }
    return c;
}

// Eight drums, four on each side; the number, or -1.
fn drum(q: vec2f) -> i32 {
    var x = array<f32, 8>(400., 450., 491., 534., 1142., 1177., 1218., 1262.);
    if (q.y < 528. || q.y > 612.) { return -1; }
    for (var i = 0; i < 8; i++) { if (abs(q.x - x[i]) < 25.) { return i; } }
    return -1;
}
// How hard a drum has just been struck: a samba in sixteenths, held by the beat.
fn stroke(i: i32) -> f32 {
    let k = u32(select(i, 7 - i, i > 3)); // 0 the outer, low one
    let low_ = level(.02 + .22 * f32(k));
    let mine = select(0., exp(-since() * 3.5), (beats() + k) % 2u == 0u);
    return clamp(mine * (.35 + .65 * now()) + .8 * low_ * low_, 0., 1.4);
}
fn near_things(q: vec2f) -> vec3f {
    let on = pic(lit, q);
    let off = pic(dark, q);
    var white = pic(accent, q);
    let more = max(on - off * .3, vec3f(0.));
    let at = vec2i(clamp(q, vec2f(0.), PIC - 1.));
    let bulb = textureLoad(bulbs, at, 0).rg * 255.;
    let x = abs(q.x - 833.);
    let m = 833. - x;
    let t = frame.time;
    let s = since();
    let b = beats();
    let roof = 262. + m * .28;
    var v = .32 + .36 * now() + .20 * pulse();
    if (bulb.y > 40.) {
        let n = floor(bulb.x / 4. + .5);
        let k = (b / 16u) % 3u;
        if (k == 1u) { v = .30 + 1.15 * level(clamp(x / 520., 0., 1.) * .85); }
        else if (k == 2u) { v = .25 + 1.2 * pow(.5 + .5 * cos((n / 5. - trip() * .9) * TAU), 2.); }
        else { v = .30 + 1.1 * select(0., exp(-s * 1.5), (u32(n) + b) % 2u == 0u) + .15 * pulse(); }
        v *= .55 + .6 * now();
    } else if (abs(q.x - 842.) < 132. && q.y > 522. && q.y < 626.) {
        // The front of the desk shows the spectrum.
        let h = (622. - q.y) / 96.;
        let l = level(abs(q.x - 842.) / 131. * .9);
        v = .40 + 1.7 * smoothstep(.16, -.12, h - l) + .15 * pulse();
    } else if (((m > 335. && m < 402.) || (m > 205. && m < 285. && q.y < roof)) && q.y > 150. && q.y < 520.) {
        // Little lamps climb up the trunks.
        v = .35 + .30 * now() + .95 * pow(.5 + .5 * cos((q.y / 95. + trip() * .55) * TAU), 3.);
    } else if (q.y > 380.) {
        v = .48 + .34 * now() + .16 * pulse() + .24 * (noise(vec2f(t * 5., floor(q.x / 46.) * 7.)) - .5);
    }
    // The palms.
    var tree = array<vec3f, 2>(vec3f(250., 135., 290.), vec3f(374., 240., 170.));
    var palm = 0.;
    for (var i = 0; i < 2; i++) { palm = max(palm, smoothstep(1.1, .75, length((vec2f(m, q.y) - tree[i].xy) / tree[i].z * vec2f(1., 1.2)))); }
    palm *= select(1., smoothstep(-55., -75., q.y - roof + 0.), m < 330.);
    let top = max(white.r, max(white.g, white.b));
    let sat = (top - min(white.r, min(white.g, white.b))) / max(top, .003);
    let own = smoothstep(.35, .6, sat) * (1. - palm); // feathers and flowers keep their colors
    let gray = vec3f(dot(white, vec3f(.3, .55, .15)));
    let depth = smoothstep(420., 620., x);
    let k = (b / 16u) % 3u;
    var on_ = .32 + .30 * now();
    if (k == 0u) { on_ += .9 * level(mix(.5, .05, depth)); }
    else if (k == 1u) { on_ += 1.0 * hit(s * 2.6 - depth, 1.5) * (.35 + .65 * now()); }
    else { on_ += select(.12 * now(), smoothstep(0., .08, s) * exp(-s * 1.2) * (.4 + .6 * now()), (b + u32(palm > .5)) % 2u == 0u); }
    let color = mix(duo(false), duo(true), palm);
    var c = mix(gray * (color * 1.5 + .04) * mix(.75, 1.8, palm), white * 1.0, own) * on_;
    let i = drum(q);
    if (i >= 0) {
        let hard = stroke(i);
        let tint = party(b / 16u + u32(select(i, 7 - i, i > 3)));
        c = gray * mix(tint * 1.7, vec3f(1.), .07) * (.25 + 1.9 * hard);
        c += vec3f(1., .9, .75) * exp(-pow((q.y - 539.) / 3., 2.)) * hard * .25 * step(.01, off.g);
    } else if (q.y > 480. && q.y < 540. && m > 370. && m < 565.) { c = vec3f(0.); }
    c += off * (vec3f(.10, .10, .14) + (duo(false) + duo(true)) * .40 * exp(-x / 420.) * smoothstep(380., 600., q.y) * (.3 + .7 * now() + .5 * pulse()));
    c += off * glare() * 1.6;
    return c + more * v * 1.1;
}
fn pavement(q: vec2f) -> vec3f {
    let t = frame.time;
    let on = pic(lit, q);
    let off = pic(dark, q);
    let deep = q.y - 622.;
    let x = abs(q.x - 842.);
    let torn = noise(vec2f(q.x * .035, q.y * .22 / (1. + deep * .008))) - .5;
    let fine = noise(vec2f(q.x * .16, q.y * .42)) - .5;
    let stone = smoothstep(.010, .060, off.g); // 1 on the white stones
    let gloss = (.35 + .9 * noise(vec2f(q.x * .11, q.y * .21) + 3.)) * smoothstep(-4., 30., deep) * mix(1., .75, stone);
    let front = exp(-pow(x / 150., 2.)) * exp(-deep / 90.);
    var c = off * .22 + max(on - off * .3, vec3f(0.)) * (.20 + .32 * now() + .18 * pulse() + front * .6 * bass());
    // Light runs along the waves, from the bay to us.
    let z = 330. / max(q.y - 470., 60.);
    let px = (q.x - 842.) / 420. * z;
    let bend = .10 * sin(px * 5.2) * z;
    let k = (beats() / 16u) % 2u;
    var run = 0.;
    if (k == 0u) { run = pow(.5 + .5 * cos((log(z) * 2.6 + bend + trip() * .30) * TAU), 4.) * (.35 + .9 * level(.1 + .5 * abs(px))); }
    else { let far = (2.1 - z + bend) / 1.5; run = 1.3 * exp(-pow((far - since() * 1.9) / .13, 2.)) * exp(-since() * .8) + .25 * pow(.5 + .5 * cos((px * 1.5 + trip() * .2) * TAU), 4.); }
    let tint = mix(duo(false), duo(true), .5 + .5 * sin(px * 2.4 + trip() * .4));
    c += off * tint * run * 9. * stone * (.35 + .75 * now());
    c += off * spots(q) * 5. + spots(q) * gloss * .03;
    // The fireworks above and in the wet shine of the stones.
    c += off * glare() * 2.6;
    let look = vec2f(842. + (q.x - 842.) * .96 + (torn + fine) * (9. + deep * .08), 330. - deep * .9 + fine * 26.);
    var m = vec3f(0.);
    for (var i = -2; i <= 2; i++) { m += fire_at(look + vec2f(f32(i) * 2.5, f32(i) * 9.)) * (3. - abs(f32(i))); }
    c += (m / (9. + 5. * max(m.r, max(m.g, m.b)) / 9.) * .62 + smoke(look) * .5) * gloss;
    // Long streaks under the four lamps.
    for (var i = 0; i < 4; i++) {
        var from_ = array<f32, 4>(650., 715., 979., 1040.);
        let r = q.x - (842. + (from_[i] - 842.) * (1. + deep * .0012)) + (torn + fine) * 16.;
        let b = beats() / 16u + u32(i);
        c += mix(party(b), party(b + 1u), change()) * exp(-r * r / (170. + deep * 2.)) * exp(-deep / 170.) * gloss * (.10 + .22 * now() + .24 * pulse()) * .75;
    }
    return c;
}
@fragment fn draw(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let q0 = at.xy / frame.size * PIC;
    let q = wind(q0);
    let what = textureSampleLevel(parts, linear, q / PIC, 0.);
    var c = vec3f(0.);
    if (what.g > .5) { c = pavement(q); }
    else {
        c = near_things(q);
        if (what.r > .01) {
            let kind = u32(textureLoad(parts, vec2i(clamp(q, vec2f(0.), PIC - 1.)), 0).b * 255. / 40. + .5);
            var far = vec3f(0.);
            if (kind == 2u) { far = bay(q); } else if (kind == 4u) { far = land(q); } else { far = sky(q); }
            if (kind != 2u) { far += over_hills(q) + smoke(q); }
            far += fire_at(q) * smoothstep(SHORE + 14., SHORE + 4., q.y);
            c = mix(c, far, what.r);
        }
        c += beams(q0);
    }
    let p = paper(q0);
    c = mix(c, p.rgb, p.a);
    return vec4f(c * 1.1, 1.);
}
