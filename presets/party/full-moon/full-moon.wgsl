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


// The beach of the Full Moon party in Thailand, ready for the night. The place is three pictures: warm lamps on,
// all lamps off, and only white lamps on palms, straw and paint, which get their colors here. The fire is a
// simulation; moon, clouds, bay, boats and beams are computed.
struct Bit { move_: vec4f, life: vec4f } // place and speed; age, length of life, kind, own number
@group(1) @binding(10) var lit: texture_2d<f32>;
@group(1) @binding(11) var dark: texture_2d<f32>;
@group(1) @binding(12) var accent: texture_2d<f32>;
@group(1) @binding(13) var parts: texture_2d<f32>; // everything behind the beach, dance floor, kind: 1 sky, 2 bay, 3 near, 4 hills and boats, 5 sand
@group(1) @binding(14) var bulbs: texture_2d<f32>; // number of the bulb, its string, sand
@group(1) @binding(20) var<storage, read_write> bits: array<Bit>;
@group(1) @binding(21) var<storage, read> bits_read: array<Bit>;
@group(1) @binding(22) var fire: texture_2d<f32>;  // heat, sparks
const PIC = vec2f(1672., 941.);
const MOON = vec2f(835., 111.);
const VIOLET = vec3f(.42, .02, 1.);
const GREEN = vec3f(.0, .72, .30);
const PINK = vec3f(1., .02, .45);
const CYAN = vec3f(0., .52, .85);
const ORANGE = vec3f(1., .20, .01);
const FLAME = vec3f(1., .34, .055);
fn linear_of(c: vec3f) -> vec3f { return c * (c * (c * .305306 + .682171) + .012523); }
fn pic(t: texture_2d<f32>, q: vec2f) -> vec3f { return linear_of(textureSampleLevel(t, linear, q / PIC, 0.).rgb); }
fn hit(d: f32, fall: f32) -> f32 { return smoothstep(-.25, .25, d) * exp(-max(d, 0.) * fall); }

// How far the new colors have come; it has its own clock, so that the next beat does not cut it short.
fn change() -> f32 { return smoothstep(0., .9, state(29u)); }

fn duo_of(k: u32, second: bool) -> vec3f { // two party colors at a time, other two every sixteen beats
    var a = array<vec3f, 8>(VIOLET, GREEN, PINK, CYAN, ORANGE, VIOLET, GREEN, PINK);
    return a[(k % 4u) * 2u + select(0u, 1u, second)];
}
fn duo(second: bool) -> vec3f { let k = beats() / 16u; return mix(duo_of(k + 3u, second), duo_of(k, second), change()); }

// --- fire: hot gas that rises, is torn by the air and burns out ---
const BITS = 45056u;
fn pcg(v: u32) -> u32 { let s = v * 747796405u + 2891336453u; let w = ((s >> ((s >> 28u) + 4u)) ^ s) * 277803737u; return (w >> 22u) ^ w; }
var<private> seed: u32;
fn rnd() -> f32 { seed = pcg(seed); return f32(seed >> 8u) / 16777216.; }

// Where it burns: x, y, size of the fire, radius of the hoop (0 for a torch).
fn hearth(k: u32) -> vec4f {
    var a = array<vec4f, 8>(vec4f(501.3, 504.5, 1., 47.4), vec4f(1172.6, 505.9, 1., 48.), vec4f(84., 303., 1.9, 0.), vec4f(1601.5, 313., 1.9, 0.),
        vec4f(230.6, 437., .72, 0.), vec4f(1441.5, 437., .72, 0.), vec4f(407.5, 456., .46, 0.), vec4f(1269., 454., .46, 0.));
    return a[k % 8u];
}
fn hearth_of(i: u32) -> u32 {
    let k = i % 64u;
    if (k < 19u) { return 0u; } if (k < 38u) { return 1u; } if (k < 47u) { return 2u; } if (k < 56u) { return 3u; }
    if (k < 58u) { return 4u; } if (k < 60u) { return 5u; } if (k == 60u) { return 6u; } if (k == 61u) { return 7u; }
    return (i / 64u) % 4u; // sparks
}
// How strongly it burns now: the hoops with the bass and the beat, the torches calmly.
fn burn(k: u32) -> f32 {
    let restless = noise(vec2f(frame.time * 2.3, f32(k) * 9.7));
    if (k < 2u) { return .42 + .28 * now() + .45 * bass() + .50 * exp(-since() * 3.) * smoothstep(.0, .06, since()) * now() + .2 * (restless - .5); }
    return .72 + .22 * now() + .20 * bass() + .5 * (restless - .5);
}
fn breeze(t: f32) -> f32 { return 13. * sin(t * .37) + 9. * sin(t * .83 + 1.); }
@compute @workgroup_size(64) fn blaze(@builtin(global_invocation_id) id: vec3u) {
    let i = id.x;
    let dt = min(frame.motion.x, .04);
    if (i >= BITS || dt <= 0.) { return; }
    seed = pcg(i ^ (bitcast<u32>(frame.time) * 31u));
    var b = bits[i];
    let k = hearth_of(i);
    let h = hearth(k);
    let spark = i % 64u >= 62u;
    let force = burn(k);
    let t = frame.time;
    if (b.life.y == 0.) { b.life = vec4f(0., .02 + rnd() * .7, 1., 0.); b.move_ = vec4f(-900., 0., 0., 0.); }
    b.life.x += dt;
    if (b.life.x >= b.life.y) {
        var p = h.xy; var v = vec2f(0.);
        if (h.w > 0.) {
            let a = rnd() * TAU;
            let o = vec2f(cos(a), sin(a));
            p += o * (h.w + (rnd() - .5) * 2.);
            v = o * (rnd() - .35) * 16. + vec2f(0., -12.);
            // Tongues of fire wander round the hoop.
            b.life.w = .55 + .75 * noise(vec2f(a * 2.2 + 9., t * 1.7 + f32(k) * 5.)) + .3 * smoothstep(.2, -1., o.y);
        } else {
            let r = sqrt(rnd()) * 8.5 * h.z; let a = rnd() * TAU;
            p += vec2f(cos(a) * r, sin(a) * r * .28);
            v = vec2f(0., -18. * h.z);
            b.life.w = 1.25 - .55 * r / (8.5 * h.z);
        }
        b.move_ = vec4f(p, v);
        b.life.x = rnd() * dt; b.life.z = 0.;
        b.life.y = (.16 + .40 * rnd()) * mix(.55, 1.15, force) * b.life.w * select(1., 1.25, h.w == 0.) * mix(.75, 1., min(h.z, 1.));
        if (spark) { b.life.z = 2.; b.life.y = (.5 + 1.5 * rnd() * rnd()) * (.5 + .7 * force); b.move_.z += (rnd() - .5) * 50.; b.move_.w -= 40. * rnd(); if (rnd() > .25 + .6 * now()) { b.move_.x = -900.; } }
    } else {
        let size = max(h.z, .5);
        // The air rolls upwards with the flame.
        let at = b.move_.xy / (19. * size) + vec2f(f32(k) * 7., t * 5.2);
        let fine = b.move_.xy / (7.5 * size) + vec2f(3., t * 8.);
        let roll = vec2f(noise(at) - .5, noise(at + 31.) - .5) * 2. + .6 * vec2f(noise(fine) - .5, noise(fine + 17.) - .5) * 2.;
        let old = b.life.x / b.life.y;
        var v = b.move_.zw;
        if (b.life.z == 2.) {
            v += (vec2f(roll.x * 420. + breeze(t) * 5., -170. - 200. * force + roll.y * 200.) - v * 1.9) * dt;
        } else {
            var pull = 0.;
            if (h.w == 0.) { pull = (h.x + breeze(t) * .012 * (h.y - b.move_.y) - b.move_.x) * 46. * old; } // the air around closes the flame to a point
            v += (vec2f(roll.x * 1250. * size * (.25 + old) + pull + breeze(t) * 9. * size, -(620. + 330. * force) * size + roll.y * 380. * size) - v * 4.6) * dt;
        }
        b.move_ = vec4f(b.move_.xy + v * dt, v);
    }
    bits[i] = b;
}
struct Hot { @builtin(position) pos: vec4f, @location(0) local: vec2f, @location(1) heat: vec2f }
@vertex fn bit_vertex(@builtin(vertex_index) v: u32, @builtin(instance_index) i: u32) -> Hot {
    var quad = array<u32, 6>(0u, 1u, 2u, 2u, 1u, 3u);
    let n = quad[v];
    let b = bits_read[i];
    var out: Hot;
    out.pos = vec4f(2., 2., 0., 1.);
    if (b.life.z == 1. || b.move_.x < -800.) { return out; }
    let corner = vec2f(select(-1., 1., (n & 1u) == 1u), select(-1., 1., n >= 2u));
    let old = clamp(b.life.x / b.life.y, 0., 1.);
    let k = hearth_of(i); let h = hearth(k);
    let speed = length(b.move_.zw);
    let axis = select(vec2f(0., -1.), b.move_.zw / max(speed, 1e-3), speed > 1.);
    var wide = 0.; var long = 0.;
    if (b.life.z == 2.) {
        wide = .62 * sqrt(max(h.z, .8)); long = wide + speed * .008;
        out.heat = vec2f(0., (1. - old) * (1. - old) * (.6 + .6 * fract(f32(i) * .371)) * 2.2);
    } else {
        let size = select(max(h.z, .42), 1., h.w > 0.);
        wide = mix(2.0, 1.25, old) * size * select(1.15, .92, h.w > 0.); long = wide * (1.5 + 1.4 * old);
        let many = select(select(.10, .017, k < 4u), .034, h.w > 0.);
        out.heat = vec2f(many * pow(1. - old, 1.25) * smoothstep(0., select(.30, .08, h.w > 0.), old) * 2.0, 0.);
    }
    let p = b.move_.xy + axis * corner.y * long * 2. + vec2f(-axis.y, axis.x) * corner.x * wide * 2.;
    out.pos = vec4f((p / PIC * 2. - 1.) * vec2f(1., -1.), 0., 1.);
    out.local = corner * 2.;
    return out;
}
@fragment fn bit_heat(s: Hot) -> @location(0) vec4f { return vec4f(s.heat * (exp(-dot(s.local, s.local)) - .018), 0., 0.); }
// Dark red where it is thin, then orange, and yellow-white where it is thick.
fn glowing(heat: vec2f) -> vec3f {
    let h = max(heat.x, 0.);
    let k = 1. - exp(-h * 1.1);
    return vec3f(1.45 * k + .25 * h * exp(-h), .95 * k * k, .42 * k * k * k * k) * smoothstep(.0, .12, h) * 1.25 + vec3f(1., .42, .09) * max(heat.y, 0.) * 1.5;
}
fn fire_at(q: vec2f) -> vec3f { return glowing(textureSampleLevel(fire, linear, q / PIC, 0.).rg); }
// The light of the fires on the things around.
fn warmth(q: vec2f) -> f32 {
    var sum = 0.;
    for (var k = 0u; k < 8u; k++) {
        let h = hearth(k);
        let o = (q - h.xy + vec2f(0., 18. * h.z)) / (62. * max(h.z, .5));
        sum += burn(k) * select(.55, 1.1, h.w > 0.) * h.z / (h.z + 1.) * 2. / (1. + dot(o, o));
    }
    return sum;
}

// --- moon, bay, hills ---
fn window(q: vec2f, a: vec2f, b: vec2f, soft: f32) -> f32 {
    let d = min(q - a, b - q);
    return smoothstep(0., soft, d.x) * smoothstep(0., soft, d.y);
}
fn wind(q: vec2f) -> vec2f {
    let t = frame.time;
    var o = vec2f(0.);
    for (var i = 0; i < 2; i++) {
        let c = select(vec2f(325., 90.), vec2f(1420., 100.), i == 1);
        let p = (q - c) / 320.;
        let r = length(p * vec2f(1., 1.15));
        let far = smoothstep(.12, .6, r) * smoothstep(1.1, .8, r) * smoothstep(290., 200., q.y);
        let s = t * .72 + f32(i) * 1.9;
        o += far * vec2f(3.0 * sin(s + p.y * 3.) + 1.5 * sin(s * 2.4 + p.x * 7.), 2.8 * sin(s * 1.3 + p.x * 4.) + 1.2 * sin(s * 3.2 + p.x * 11.));
    }
    // Painted cloths belly in the wind, boats ride on the water.
    let cloth = window(q, vec2f(12., 256.), vec2f(250., 352.), 34.) + window(q, vec2f(1442., 242.), vec2f(1636., 362.), 34.);
    o += cloth * vec2f(1.2 * sin(t * 1.9 + q.x * .045), 3.6 * sin(t * 1.5 - q.x * .035) + 1.5 * sin(t * 2.9 - q.x * .07));
    let boat1 = window(q, vec2f(405., 345.), vec2f(540., 402.), 9.); let boat2 = window(q, vec2f(1120., 348.), vec2f(1260., 408.), 9.);
    o.y += boat1 * (1.5 * sin(t * .9) + (q.x - 472.) * .013 * sin(t * .7 + 1.)) + boat2 * (1.5 * sin(t * .8 + 2.) + (q.x - 1190.) * .013 * sin(t * .66));
    return q + o;
}
fn sky(q: vec2f) -> vec3f {
    let t = frame.time;
    let o = q - MOON;
    let r = length(o);
    let cloud = fbm(vec2f(q.x * .0052 - t * .022, q.y * .013 + t * .003) + .6 * fbm(q * .012 + vec2f(-t * .012, 3.)));
    let veil = smoothstep(.46, .86, cloud) * smoothstep(272., 150., q.y);
    var c = pic(lit, q) * mix(1.1, .55, veil);
    c += vec3f(.80, .88, 1.) * smoothstep(40.5, 38., r) * (.06 + .16 * bass());
    let halo = exp(-max(r - 38., 0.) / 26.) * .10 + exp(-max(r - 38., 0.) / 120.) * .055;
    c += vec3f(.55, .72, 1.) * halo * (.45 + .9 * bass() + .2 * pulse()) * step(38., r);
    c += vec3f(.60, .72, 1.) * veil * exp(-r / 165.) * .13 * (.7 + .5 * now()) * smoothstep(30., 60., r);
    // The fine colored ring that a full moon draws in thin clouds.
    let ring = (r - 92. - 16. * bass()) / 15.;
    c += (vec3f(1., .35, .2) * exp(-pow(ring - .8, 2.)) + vec3f(.15, .5, 1.) * exp(-pow(ring + .8, 2.))) * (.012 + .05 * veil) * (.3 + now());
    c += (duo(false) * smoothstep(900., 500., q.x) + duo(true) * smoothstep(770., 1170., q.x)) * veil * .035 * now();
    c *= mix(1., .5, smoothstep(170., 280., q.y));
    let id = floor(q / 13.); let h = hash(id);
    let p = (id + .2 + .6 * vec2f(hash(id + 4.), hash(id + 9.))) * 13.;
    c += vec3f(.8, .87, 1.) * step(.89, h) * exp(-dot(q - p, q - p) * 1.6) * (.26 + .24 * sin(t * (1. + 2. * hash(id + 2.)) + h * 90.)) * (1. - veil) * smoothstep(275., 200., q.y) * smoothstep(60., 130., r);
    return c;
}
fn bay(q: vec2f) -> vec3f {
    let t = frame.time;
    let on = pic(lit, q);
    let off = pic(dark, q);
    let deep = max(q.y - 280., 0.);
    let z = 90. / (deep + 8.) + .75;
    let w1 = noise(vec2f((q.x - 837.) * .034 * z + t * .28, z * 11. + deep * .30 - t * .9));
    let w2 = noise(vec2f((q.x - 837.) * .11 * z - t * .45, z * 24. + deep * .62 - t * 1.5));
    let wave_ = w1 * .55 + w2 * .45;
    var c = on * (.20 + 1.5 * smoothstep(.2, .8, wave_)) * (.75 + .4 * now());
    // The road of the moon.
    let x = (q.x - 837.) / (30. + deep * .16 + 14. * bass());
    c += vec3f(.72, .84, 1.) * exp(-x * x) * smoothstep(.52, .74, wave_ + .06 * exp(-x * x)) * (.20 + .85 * bass() + .2 * pulse()) * smoothstep(0., 8., deep) * exp(-deep / 420.);
    // Colors of the party on the crests.
    c += (duo(false) * smoothstep(860., 560., q.x) + duo(true) * smoothstep(810., 1110., q.x)) * smoothstep(.5, .8, wave_) * .10 * now() * smoothstep(60., 240., deep);
    // Fire in the water behind the hoops.
    for (var i = 0u; i < 2u; i++) { let h = hearth(i); let o = (q.x - h.x) / 46.; c += FLAME * exp(-o * o) * smoothstep(.45, .75, wave_) * burn(i) * .20 * smoothstep(120., 230., deep); }
    // Small waves on the shore; the sea here glows blue where it is stirred.
    for (var i = 0; i < 2; i++) {
        let f = fract(t * .10 + f32(i) * .5);
        let line = 250. + 26. * sin(f * PI * .5) + 11. * noise(vec2f(q.x * .014, t * .15 + f32(i) * 9.));
        let d = deep - line;
        let foam = exp(-d * d * select(.035, .5, d > 0.)) * pow(noise(vec2f(q.x * .06 + f32(i) * 7., t * .5)), 2.) * (.4 + .9 * noise(vec2f(q.x * .3, q.y * .5 - t))) * sin(f * PI);
        c += (vec3f(.55, .60, .7) * .10 + vec3f(.0, .35, 1.) * (.12 + .55 * level(.1))) * foam;
    }
    return c + off * .25;
}
fn hills(q: vec2f) -> vec3f {
    let on = pic(lit, q); let off = pic(dark, q);
    let side = select(duo(false), duo(true), q.x > 837.);
    return on * (.7 + .35 * now() + .15 * pulse()) + off * (vec3f(.16, .20, .30) + side * .7 * now() * (.4 + .6 * level(.3)));
}
fn beams(q: vec2f) -> vec3f {
    var from_ = array<vec2f, 4>(vec2f(602., 571.), vec2f(686., 575.), vec2f(983.5, 575.), vec2f(1073.5, 571.));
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
        if (k == 0u) { a = side * (.36 - .62 * f + .22 * sin(trip() * .34 + f * 1.2)); }
        else if (k == 1u) { let odd = (b + u32(f)) % 2u == 0u; a = side * mix(select(.70, .10, odd), select(.10, .70, odd), snap); }
        else if (k == 2u) { a = .60 * sin(trip() * .40 + f32(i) * .8); }
        else { a = side * (.20 + .30 * f + .16 * sin(trip() * .5)); }
        let r = max(length(o), 1.);
        let angle = atan2(o.x, -o.y) - a;
        let color = mix(duo(inner), vec3f(1.), .04);
        let v = (.38 + .75 * level(.06 + .28 * f) + .25 * pulse());
        let w = .050 + 3. / r;
        var body = (.40 * exp(-pow(angle / w, 2.) * 1.3) + .5 * exp(-pow(angle / w, 2.) * 7.)) * (1. - .5 * full);
        let step_ = .12;
        let n = clamp(round(angle / step_), -1., 1.);
        body += full * .6 * exp(-pow((angle - n * step_) / (.014 + 1.6 / r), 2.));
        c += color * body * v * exp(-r / 260.) * smoothstep(0., 16., r);
        c += (color + .3) * exp(-dot(o, o) / 60.) * v * 1.7;
    }
    let mist = .18 + 1.15 * fbm(q * vec2f(.006, .008) + vec2f(frame.time * .06, frame.time * .05));
    return c * mist * mix(.35, 1.0, now());
}
fn spots(q: vec2f) -> vec3f { // colored spots walk over the deck
    let z = 330. / max(q.y - 420., 40.);
    let p = vec2f((q.x - 837.) / 420. * z, z);
    var c = vec3f(0.);
    for (var i = 0; i < 5; i++) {
        let f = f32(i);
        let at = vec2f(.95 * sin(trip() * .31 + f * 1.9), 1.45 + .72 * cos(trip() * .25 + f * 2.6));
        c += duo(i % 2 == 0) * smoothstep(1., .30, length((p - at) * vec2f(1., .85)) / .32) * (.35 + .75 * level(f * .16));
    }
    return c * (.35 + .75 * now());
}

// Turns the colors of the paint, slowly.
fn turned(c: vec3f, a: f32) -> vec3f { let k = vec3f(.57735); return max(c * cos(a) + cross(k, c) * sin(a) + k * dot(k, c) * (1. - cos(a)), vec3f(0.)); }
fn off_side(x: f32) -> vec3f { return mix(duo(false), duo(true), .5 + .5 * sin(x * .006 + trip() * .3)); }
fn beach(q: vec2f) -> vec3f {
    let on = pic(lit, q);
    let off = pic(dark, q);
    let white = pic(accent, q);
    let more = max(on - off * .3, vec3f(0.));
    let mark = textureLoad(bulbs, vec2i(clamp(q, vec2f(0.), PIC - 1.)), 0).rg * 255.;
    let x = abs(q.x - 837.);
    let t = frame.time;
    let s = since();
    let b = beats();
    var v = .46 + .34 * now() + .16 * pulse() + .24 * (noise(vec2f(t * 5., floor(q.x / 46.) * 7.)) - .5);
    if (mark.y > 40.) {
        let n = floor(mark.x / 4. + .5);
        let k = (b / 16u) % 3u;
        if (k == 0u) { v = .30 + 1.15 * level(fract(n / 9.) * .85); }
        else if (k == 1u) { v = .25 + 1.2 * pow(.5 + .5 * cos((n / 5. - trip() * .9) * TAU), 2.); }
        else { v = .30 + 1.1 * select(0., exp(-s * 1.5), (u32(n) + b) % 2u == 0u) + .15 * pulse(); }
        v *= .6 + .6 * now();
    } else if (x < 95. && q.y > 503. && q.y < 580.) {
        // The bamboo of the desk shows the spectrum.
        let h = (578. - q.y) / 74.;
        v = .34 + 1.3 * smoothstep(.16, -.12, h - level(x / 95. * .9)) + .15 * pulse();
    } else if (x < 120. && q.y > 385. && q.y < 432.) {
        v = .45 + 1.0 * level(select(.35, .05, x < 40.));
    } else if (q.y > 385. && q.y < 462.) { v = .42 + .9 * level(hash(vec2f(floor(q.x / 48.), 2.)) * .8); } // the baskets with lamps
    var c = more * v * 1.1;
    // Colored lamps on palms and straw; paint that glows by itself in the black light.
    let top = max(white.r, max(white.g, white.b));
    let sat = (top - min(white.r, min(white.g, white.b))) / max(top, .003);
    let cloth = window(q, vec2f(5., 250.), vec2f(256., 356.), 3.) + window(q, vec2f(1436., 236.), vec2f(1642., 366.), 3.);
    let board = window(q, vec2f(288., 392.), vec2f(372., 553.), 3.) + window(q, vec2f(1298., 392.), vec2f(1376., 553.), 3.);
    let paint = clamp(cloth + board, 0., 1.) * smoothstep(.30, .55, sat);
    let leaf = smoothstep(1.05, 1.3, white.g / max(white.r, .002)) * smoothstep(1.1, 1.5, white.g / max(white.b, .002)) * step(q.y, 700.);
    let own = smoothstep(.35, .6, sat) * (1. - leaf);
    let gray = vec3f(dot(white, vec3f(.3, .55, .15)));
    let palm = smoothstep(300., 180., q.y);
    let depth = smoothstep(180., 780., x);
    let k = b / 16u;
    let bright = .30 + .28 * now() + mix(play(k + 2u, depth, palm), play(k, depth, palm), change());
    let color = mix(duo(false), duo(true), palm * leaf);
    c += mix(gray * (color * 1.5 + .04) * mix(1., 1.9, leaf), white * (.8 + .5 * now()), own) * bright * (1. - paint);
    let bloom = .45 + .4 * now() + .9 * level(select(.12, .45, cloth > .5)) + .25 * pulse();
    c += turned(white / max(top, .05) * pow(top, .75), .55 * sin(trip() * .25 + q.y * .012)) * paint * bloom * .72;
    // Moon, fire and party on everything.
    c += off * (vec3f(.13, .16, .24) + FLAME * warmth(q) * 1.8 + (duo(false) + duo(true)) * .30 * exp(-x / 420.) * smoothstep(380., 600., q.y) * (.3 + .7 * now() + .5 * pulse()));
    return c;
}
// Three ways to play for the lamps in the palms; every sixteen beats one goes over into the next.
fn play(k: u32, depth: f32, palm: f32) -> f32 {
    let s = since();
    if (k % 3u == 0u) { return .85 * level(mix(.5, .05, depth)); }
    if (k % 3u == 1u) { return .95 * hit(s * 2.4 - depth, 1.4) * (.35 + .65 * now()); }
    return select(.12 * now(), smoothstep(0., .08, s) * exp(-s * 1.2) * (.4 + .6 * now()), (beats() + u32(palm > .5)) % 2u == 0u);
}
fn sand(q: vec2f) -> vec3f {
    let on = pic(lit, q); let off = pic(dark, q);
    var c = max(on - off * .3, vec3f(0.)) * (.24 + .28 * now() + .12 * pulse());
    let party_ = off_side(q.x) * (.35 + .8 * level(.05)) * (.35 + .75 * now()) * select(.8, 1.5, q.y > 780.) * exp(-abs(q.x - 837.) / 900.);
    c += off * (vec3f(.12, .15, .24) + FLAME * warmth(q) * 1.9 + party_ * 1.0);
    return c;
}
fn dance_floor(q: vec2f) -> vec3f {
    let t = frame.time;
    let on = pic(lit, q);
    let off = pic(dark, q);
    let deep = q.y - 590.;
    let x = abs(q.x - 837.);
    let torn = noise(vec2f(q.x * .035, q.y * .26 / (1. + deep * .008))) - .5;
    let fine = noise(vec2f(q.x * .15, q.y * .45)) - .5;
    let grain = .35 + 10. * dot(off, vec3f(.33));
    let gloss = grain * smoothstep(-3., 24., deep) * (.6 + .8 * noise(vec2f(q.x * .06, q.y * .14)));
    let front = exp(-pow(x / 100., 2.)) * exp(-deep / 110.);
    var c = off * vec3f(.18, .21, .30) + max(on - off * .3, vec3f(0.)) * (.20 + .30 * now() + .18 * pulse() + front * .6 * bass());
    c += off * FLAME * warmth(q) * 2.4;
    // Rings of light go out from the middle, as from a drum.
    let z = 330. / max(q.y - 420., 60.);
    let p = vec2f((q.x - 837.) / 420. * z, (z - 1.25) * 1.25);
    let r = length(p);
    let l = mix(ring_play(beats() / 16u + 1u, r, p), ring_play(beats() / 16u, r, p), change());
    c += off * mix(duo(false), duo(true), .5 + .5 * sin(r * 4. - trip() * .5)) * l * 8. * (.35 + .75 * now());
    c += off * spots(q) * 5. + spots(q) * gloss * .03;
    // Fire and moon in the oiled wood.
    let look = vec2f(q.x + (torn * 14. + fine * 8.) * (.5 + deep * .006), 585. - deep * 1.0 + fine * (14. + deep * .12) + torn * 16.);
    var m = vec3f(0.);
    for (var i = -2; i <= 2; i++) { m += fire_at(look + vec2f(f32(i) * 1.6, f32(i) * 7.)) * (3. - abs(f32(i))); }
    c += m / 9. * gloss * .42;
    let path = (q.x - 837. + torn * 40.) / (40. + deep * .12);
    c += vec3f(.70, .82, 1.) * exp(-path * path) * gloss * (.03 + .09 * bass()) * smoothstep(30., 120., deep);
    for (var i = 0; i < 4; i++) {
        var from_ = array<f32, 4>(602., 686., 983.5, 1073.5);
        let e = q.x - (837. + (from_[i] - 837.) * (1. + deep * .0010)) + (torn + fine) * 14.;
        c += duo(i == 1 || i == 2) * exp(-e * e / (140. + deep * 2.4)) * exp(-deep / 150.) * gloss * (.12 + .24 * now() + .26 * pulse()) * .8;
    }
    return c;
}
fn ring_play(k: u32, r: f32, p: vec2f) -> f32 {
    if (k % 2u == 0u) { return .9 * exp(-pow((r - since() * 1.7) / .15, 2.)) * exp(-since() * .9) * smoothstep(0., .07, since()) + .20 * level(clamp(r * .7, 0., 1.)); }
    let a = atan2(p.y, p.x) / TAU;
    return pow(.5 + .5 * cos((a * 3. + r * .8 - trip() * .22) * TAU), 4.) * (.25 + .7 * level(clamp(r * .7, 0., 1.)));
}
@fragment fn draw(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let q0 = at.xy / frame.size * PIC;
    let q = wind(q0);
    let what = textureSampleLevel(parts, linear, q / PIC, 0.);
    var c = vec3f(0.);
    if (what.g > .5) { c = dance_floor(q); }
    else {
        c = beach(q);
        let kind = u32(textureLoad(parts, vec2i(clamp(q, vec2f(0.), PIC - 1.)), 0).b * 255. / 40. + .5);
        let ground = textureSampleLevel(bulbs, linear, q / PIC, 0.).b;
        if (ground > .01) { c = mix(c, sand(q), ground); }
        if (what.r > .01) {
            var far = vec3f(0.);
            if (kind == 4u) { far = hills(q); } else if (q.y > 280.) { far = bay(q); } else { far = sky(q); }
            // Smoke of the party over the water.
            let m = fbm(vec2f(q.x * .007 + frame.time * .05, q.y * .014 - frame.time * .05));
            far += (duo(false) * smoothstep(860., 600., q.x) + duo(true) * smoothstep(810., 1070., q.x)) * smoothstep(.35, .8, m) * exp(-abs(q.y - 500.) / 70.) * (.02 + .10 * now()) * smoothstep(440., 300., abs(q.x - 837.));
            c = mix(c, far, what.r);
        }
        if (q0.y < 800.) { c += beams(q0) * select(.55, 1., what.r > .5); }
    }
    // Fire stands before what is behind it, and hides it where it is thick.
    let heat = textureSampleLevel(fire, linear, q0 / PIC, 0.).rg;
    c = c * exp(-heat.x * .6) + glowing(heat);
    return vec4f(c * 1.1, 1.);
}
