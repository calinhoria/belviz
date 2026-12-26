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


// An English farm at dusk, before the gates open. The place is three pictures: lamps on, all lamps off, and only white
// lamps on pyramid, flags, stones and spider, which get their colors here. Flames, sparks, shells and paper are a
// simulation; light on the pyramid, waving flags, stars, rain, beams, lasers and what the puddles mirror are computed.
struct Bit { move_: vec4f, life: vec4f } // place and speed; age, length of life, kind
@group(1) @binding(10) var lit: texture_2d<f32>;
@group(1) @binding(11) var dark: texture_2d<f32>;
@group(1) @binding(12) var accent: texture_2d<f32>;
@group(1) @binding(13) var parts: texture_2d<f32>; // field, sky, hills
@group(1) @binding(14) var stage: texture_2d<f32>; // flags, spider, pyramid with its towers
@group(1) @binding(20) var<storage, read_write> bits: array<Bit>;
@group(1) @binding(21) var<storage, read> bits_read: array<Bit>;
@group(1) @binding(22) var fire: texture_2d<f32>;  // heat, sparks, two colors of paper and shells
@group(1) @binding(23) var ids: texture_2d<f32>;   // number of the flag, or of the stone from 100 on; puddles; distance from the flag pole
const PIC = vec2f(1672., 941.);
const FOOT = 522.;  // where the stage meets the field
const TOP = vec2f(829., 224.); // the top of the pyramid
const VIOLET = vec3f(.36, .02, 1.);
const AQUA = vec3f(.0, .72, .72);
const SUN = vec3f(1., .30, .02);
const ROSE = vec3f(1., .02, .38);
const BLUE = vec3f(.0, .22, 1.);
const LIME = vec3f(.02, .80, .16);
const FLAME = vec3f(1., .34, .055);
fn linear_of(c: vec3f) -> vec3f { return c * (c * (c * .305306 + .682171) + .012523); }
fn pic(t: texture_2d<f32>, q: vec2f) -> vec3f { return linear_of(textureSampleLevel(t, linear, q / PIC, 0.).rgb); }
// How far the new colors have come; it has its own clock, so that the next beat does not cut it short.
fn change() -> f32 { return smoothstep(0., .9, state(29u)); }


fn duo_of(k: u32, second: bool) -> vec3f { // two colors at a time, other two every sixteen beats
    let p = k % 4u;
    if (second) { return select(select(select(SUN, AQUA, p == 2u), SUN, p == 1u), ROSE, p == 0u); }
    return select(select(select(ROSE, VIOLET, p == 2u), BLUE, p == 1u), LIME, p == 0u);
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
// Every thirty-two beats the stage goes black for a moment, and then everything comes at once.
fn master() -> f32 { return select(1., mix(1., .05, smoothstep(.30, .40, phase())), beats() % 32u == 31u && go() > .4); }

// --- flames and sparks on the edge of the stage ---
const BITS = 45056u;
fn pcg(v: u32) -> u32 { let s = v * 747796405u + 2891336453u; let w = ((s >> ((s >> 28u) + 4u)) ^ s) * 277803737u; return (w >> 22u) ^ w; }
var<private> seed: u32;
fn rnd() -> f32 { seed = pcg(seed); return f32(seed >> 8u) / 16777216.; }


fn flame_x(k: u32) -> f32 { let i = k % 6u; return select(select(select(select(select(1516., 1352., i == 4u), 1010., i == 3u), 652., i == 2u), 1516., i == 1u), 1352., i == 0u); } // the two guns of the spider, and the edge of the stage
fn flame_y(k: u32) -> f32 { let i = k % 6u; return select(330., 497., i == 2u || i == 3u); }
fn jet_x(k: u32) -> f32 { let i = k % 8u; return select(select(select(select(select(select(select(1140., 1092., i == 6u), 962., i == 5u), 898., i == 4u), 764., i == 3u), 700., i == 2u), 577., i == 1u), 530., i == 0u); }
// How high the flames go now: a shot on the beat, only when the song is loud.
fn shot(k: u32) -> f32 {
    let s = since(); let b = beats(); let l = look();
    var mine = b % 2u == 0u || go() > .8;
    if (l == 1u) { mine = (k % 2u) == b % 2u; }
    if (l == 2u) { mine = b % 4u == select(0u, 2u, k > 1u); }
    let v = select(0., 1., mine) * smoothstep(.0, .04, s) * exp(-s * 3.4) * go() * select(.72, 1., k < 2u);
    return max(v, 1.02 * smoothstep(0., .05, drop()) * smoothstep(1.5, .6, drop()) * (.8 + .35 * sin(drop() * 23. + f32(k) * 2.))) * master();
}
// The spark fountains run along the stage, or stand all together.
fn jet(k: u32) -> f32 {
    let b = beats(); let p = (b / 16u) % 3u;
    let far = select(3u - k, k - 4u, k > 3u);
    var v = 0.;
    if (p == 0u) { v = select(0., 1., (far < 2u) == ((b / 4u) % 2u == 0u)); }
    else if (p == 1u) { v = select(0., 1., far == (b / 2u) % 4u); }
    else { v = select(.0, 1., b % 8u < 4u); }
    // They rise in a quarter of a second, so that the whole wall does not flash.
    var hold = array<u32, 3>(4u, 2u, 8u);
    if (b % hold[p] == 0u) { v *= smoothstep(0., .28, since()); }
    return max(v * go() * (.80 + .4 * bass()), 1.25 * smoothstep(0., .1, drop()) * smoothstep(3.2, 2.4, drop()));
}
// Sparks rain from both edges of the pyramid after the drop, and on some beats.
fn edges() -> f32 { return max(smoothstep(0., .3, drop()) * smoothstep(6., 4., drop()), go() * f32(look() == 2u) * smoothstep(0., .3, since() + state(30u) * f32(beats() % 8u))); }
@compute @workgroup_size(64) fn blaze(@builtin(global_invocation_id) id: vec3u) {
    let i = id.x;
    let dt = min(frame.motion.x, .04);
    if (i >= BITS || dt <= 0.) { return; }
    seed = pcg(i ^ (bitcast<u32>(frame.time) * 31u));
    var b = bits[i];
    let n = i % 64u;
    let t = frame.time;
    if (b.life.y == 0.) { b.life = vec4f(0., .02 + rnd() * .9, 3., 0.); b.move_ = vec4f(-900., 0., 0., 0.); }
    if (n >= 54u && n < 58u) { // four shells burst over the hills
        let k = n - 54u; let f = f32(k);
        let d = drop() - .12 - .30 * f;
        let beat_ = beats() % 16u == k * 2u && since() < .2 && go() > .55 && (beats() / 16u) % 2u == 0u;
        if (b.life.z != 4. && ((d >= 0. && d < .25) || beat_)) { // a window, so that no slow frame can miss it
            let w = vec2f(f * 3.7, f32(beats() % 97u));
            let side = select(-1., 1., k % 2u == 0u);
            let c = vec2f(837. + side * (170. + 400. * hash(w)), 75. + 90. * hash(w + 3.));
            let z = rnd() * 2. - 1.; let a = rnd() * TAU; let q = sqrt(1. - z * z);
            let v = (250. + 90. * hash(w + 7.)) * (.86 + .14 * rnd());
            b.move_ = vec4f(c, q * cos(a) * v, z * v);
            b.life = vec4f(0., .8 + .9 * rnd(), 4., f32(k / 2u % 2u));
        } else if (b.life.z == 4.) {
            b.life.x += dt;
            let v = b.move_.zw + (vec2f(0., 70.) - b.move_.zw * 2.3) * dt;
            b.move_ = vec4f(b.move_.xy + v * dt, v);
            if (b.life.x >= b.life.y) { b.life.z = 3.; }
        }
        bits[i] = b; return;
    }
    if (n == 63u || n == 62u) { // sparks along the edges of the pyramid
        b.life.x += dt;
        if (b.life.x >= b.life.y) {
            if (rnd() < edges()) {
                let u = rnd(); let side = select(-1., 1., rnd() > .5);
                b.move_ = vec4f(TOP.x + side * u * 236., TOP.y + 4. + u * 258., side * (20. + 70. * rnd()), -60. * rnd()); b.life = vec4f(0., .35 + .55 * rnd(), 1., .7 + rnd());
            } else { b.move_.x = -900.; b.life = vec4f(0., .05 + .1 * rnd(), 3., 0.); }
        }
        let v = b.move_.zw + (vec2f(0., 420.) - b.move_.zw * 1.6) * dt; b.move_ = vec4f(b.move_.xy + v * dt, v); bits[i] = b; return;
    }
    if (n >= 58u && drop() < .25 && (b.life.z != 5. || b.life.x > 1.)) { // confetti from four cannons
        let k = (i / 64u) % 4u; let side = select(-1., 1., k % 2u == 0u); let far = select(262., 560., k > 1u);
        let v = 420. + 900. * rnd(); let a = (rnd() - .5) * 1.0 - side * .14;
        b.move_ = vec4f(829. + side * far, 515., sin(a) * v, -cos(a) * v);
        b.life = vec4f(0., 3.5 + 3.5 * rnd(), 5., rnd());
    }
    b.life.x += dt;
    if (b.life.x >= b.life.y) {
        b.life.x = rnd() * dt;
        if (n < 30u) {
            let k = n / 5u; let f = shot(k);
            let r = (rnd() - .5) * 2.;
            if (f > .06) {
                b.move_ = vec4f(flame_x(k) + r * 3.5, flame_y(k), r * 34., -(110. + 900. * f * (.35 + .65 * rnd())));
                b.life.y = (.16 + .42 * rnd()) * (.5 + .7 * f) * (1.15 - .4 * abs(r)); b.life.z = 0.; b.life.w = f;
            } else { b.move_.x = -900.; b.life.y = .02 + .04 * rnd(); b.life.z = 3.; }
        } else if (n < 54u) {
            let k = (n - 30u) / 3u; let f = jet(k);
            if (f > .05) {
                let a = (rnd() + rnd() - 1.) * .17; let v = (170. + 420. * sqrt(rnd())) * f;
                b.move_ = vec4f(jet_x(k) + (rnd() - .5) * 3., 494., sin(a) * v, -cos(a) * v);
                b.life.y = .18 + .50 * rnd(); b.life.z = 1.; b.life.w = .5 + rnd();
            } else { b.move_.x = -900.; b.life.y = .03 + .05 * rnd(); b.life.z = 3.; }
        } else { // a little chaff of the hay in the light
            b.move_ = vec4f(rnd() * PIC.x, 420. + 480. * rnd(), 0., 0.);
            b.life.y = 3. + 5. * rnd(); b.life.z = select(3., 2., rnd() < .05); b.life.w = rnd();
        }
    } else if (b.life.z != 3.) {
        var v = b.move_.zw;
        let p = b.move_.xy;
        if (b.life.z == 0.) {
            let old = b.life.x / b.life.y; let k = n / 5u;
            let at = p / 21. + vec2f(f32(k) * 7., t * 6.); let fine = p / 8. + vec2f(3., t * 9.);
            let roll = vec2f(noise(at) - .5, noise(at + 31.) - .5) * 2. + 1.2 * vec2f(noise(fine) - .5, noise(fine + 17.) - .5);
            v += (vec2f(roll.x * 5200. * (.10 + old) + (flame_x(k) - p.x) * 22. * old, -(200. + 900. * b.life.w) * (.12 + 1.05 * hash(vec2f(f32(i % 8191u), 5.))) + roll.y * 900.) - v * 3.1) * dt;
        } else if (b.life.z == 1.) { v += (vec2f(0., 520.) - v * 1.25) * dt; }
        else if (b.life.z == 5.) { // paper turns and sways as it falls
            let w = b.life.w * 40.;
            v += (vec2f(70. * sin(t * (2. + b.life.w * 3.) + w) + 40. * sin(t * .7), 95. + 40. * sin(t * 5. + w * 3.)) - v * 1.0) * dt * vec2f(2.4);
        } else {
            let at = p / 90. + vec2f(t * .2, 0.);
            v += (vec2f(noise(at) - .5, noise(at + 9.) - .62) * 90. - v) * dt;
        }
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
    if (b.life.z == 0.) {
        wide = (1.5 + 5.2 * sin(PI * pow(old, .55))) * (.65 + .4 * b.life.w); long = wide * (1.5 + 1.5 * old);
        out.heat = vec4f(.034 * pow(1. - old, 1.1) * smoothstep(0., .12, old), 0., 0., 0.);
    } else if (b.life.z == 1.) {
        wide = .48; long = .5 + speed * .012;
        out.heat = vec4f(0., (1. - old) * b.life.w * .62, 0., 0.);
    } else if (b.life.z == 4.) {
        wide = .80; long = .8 + speed * .016;
        let v = pow(1. - old, 1.4) * 1.9 * select(1., .3 + 1.4 * fract(f32(i) * .37 + frame.time * 9.), old > .5);
        out.heat = vec4f(0., v * .22 * step(old, .35), v * (1. - b.life.w), v * b.life.w);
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
// Dark red where it is thin, then orange, and yellow-white where it is thick.
fn glowing(heat: vec2f) -> vec3f {
    let h = max(heat.x, 0.);
    let k = 1. - exp(-h * 1.1);
    return vec3f(1.45 * k + .25 * h * exp(-h), .95 * k * k, .42 * k * k * k * k) * smoothstep(.0, .12, h) * 1.35 + vec3f(1., .60, .27) * max(heat.y, 0.) * 1.5;
}
fn warmth(q: vec2f) -> f32 { // light of flames and sparks on the things around
    var sum = 0.;
    for (var k = 0u; k < 6u; k++) { let f = shot(k); let o = (q - vec2f(flame_x(k), flame_y(k) - 12. - 70. * f)) / 85.; sum += f * .75 / (1. + dot(o, o)); }
    for (var k = 0u; k < 8u; k++) { let o = (q - vec2f(jet_x(k), 465.)) / 60.; sum += jet(k) * .28 / (1. + dot(o, o)); }
    return sum;
}

// --- stage ---
fn aurora(q: vec2f, foot: f32, high: f32) -> vec3f { // slow flames of light on the screens, as high as the notes
    let t = frame.time;
    let x = (q.x - 837.) * .012;
    let y = (foot - q.y) / high;
    let bend = fbm(vec2f(x * 1.3, y * 1.6 - trip() * .30)) - .5;
    let a = fbm(vec2f(x * 2.1 + bend * 2.6, y * 1.1 - trip() * .55 + 4.));
    let b = fbm(vec2f(x * 1.6 - bend * 2.2 + 11., y * .9 - trip() * .42));
    let tall = .30 + .85 * level(clamp(abs(q.x - 837.) / 330., 0., 1.) * .9);
    let v = smoothstep(.44, .72, a + (tall - y) * .22); let w = smoothstep(.46, .74, b + (tall - y) * .18);
    let thread = exp(-pow((a - .56) / .025, 2.)) + .8 * exp(-pow((b - .55) / .022, 2.));
    let torn = .25 + .75 * smoothstep(.30, .75, fbm(vec2f(q.x * .045 + bend * 5., q.y * .013 + trip() * .9)));
    return (duo(false) * v * v * torn + duo(true) * w * w * torn + mix(duo(false), vec3f(1.), .02) * thread * .6 * torn) * (.18 + .85 * now() + .3 * pulse());
}
fn graphics(q: vec2f, mid: bool) -> vec3f { // hard pictures for the screens, a new one with every look
    let o = (q - vec2f(832., 432.)) * vec2f(1., 1.1) * 1.4;
    let r = length(o); let l = look(); let hit_ = .30 + 1.5 * kick() + 1.2 * boom(1.5);
    if (l == 1u) { // rings fly out of the desk
        let w = fract(r * .017 - trip() * .85); let a = atan2(o.y, o.x) * 8. / TAU;
        return mix(duo(false), duo(true), step(.5, fract(r * .0085 - trip() * .425))) * smoothstep(.62, .70, w) * smoothstep(1., .94, w) * (.4 + 1.3 * step(.5, fract(a + trip() * .25))) * hit_;
    }
    if (l == 2u) { // bars jump four times a beat
        let n = floor((q.x - 832.) / 13.); let h = hash(vec2f(n, f32(tick(4u) % 512u)));
        return mix(duo(h > .8), vec3f(1.), .15 * step(.93, h)) * step(.52, h) * exp(-after(4u) * 1.6) * smoothstep(.0, .12, fract((q.x - 832.) / 13.)) * (.35 + 1.3 * go());
    }
    if (l == 3u) { // the spectrum, as high as the arch
        let x = abs(q.x - 837.); let n = floor(x / 10.); let foot = 490.;
        let y = (foot - q.y) / 100.; let v = level(clamp(n * 10. / 130., 0., 1.) * .9 + .02);
        return mix(duo(false), duo(true), clamp(y, 0., 1.)) * smoothstep(.02, -.02, y - v * v * 1.05) * step(.2, fract(x / 10.)) * step(.22, fract((foot - q.y) / 6.)) * (.5 + 1.1 * go() + .8 * kick());
    }
    return aurora((q - vec2f(832., 490.)) * 1.3 + vec2f(837., 520.), 520., 150.) * (.25 + 1.5 * kick() + 1.2 * boom(1.2)) * 1.5;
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
// Pictures of light on the cloth of the pyramid. u goes across, v down from the top.
fn painted(q: vec2f) -> vec3f {
    let o = q - TOP; let v = o.y / 262.; let u = o.x / max(o.y * .92 + 6., 1.); let l = look(); let s = since(); let t = trip();
    let shock = 1.8 * exp(-pow((v - drop() * 1.1) / .16, 2.)) * smoothstep(1.4, .7, drop()) + .8 * boom(1.2);
    if (l == 0u) { // chevrons run down from the top
        let w = fract(v * 5. - abs(u) * .8 - t * .55); let k = floor(v * 5. - abs(u) * .8 - t * .55);
        return mix(duo(false), duo(true), step(.5, fract(k * .5))) * smoothstep(.0, .06, w) * smoothstep(.62, .52, w) * (.35 + 1.4 * kick() + shock);
    }
    if (l == 1u) { // the notes fill it from the ground
        let e = level(abs(u) * .8); let f = 1. - v;
        return mix(duo(false), duo(true), smoothstep(.0, 1., f * 1.3)) * (.10 + 1.3 * smoothstep(.02, -.02, f - .08 - e * 1.0)) * step(.16, fract(f * 22.)) * (.6 + .8 * kick()) + duo(true) * shock * .8;
    }
    if (l == 2u) { // panes of glass that jump
        let k = vec2f(floor((u + 1.) * 4. + floor(v * 7.) * .5), floor(v * 7.)); let h = hash(k + f32(tick(2u) % 256u));
        let m = abs(fract(vec2f((u + 1.) * 4. + floor(v * 7.) * .5, v * 7.)) - .5);
        return mix(duo(false), duo(true), step(.5, hash(k + 7.))) * step(.42, h) * exp(-after(2u) * .9) * smoothstep(.5, .43, max(m.x, m.y)) * (.35 + 1.2 * go()) + duo(false) * shock;
    }
    // ink flows over it
    let p = vec2f(o.x * .010, o.y * .012); let n = fbm(p * 1.4 + vec2f(t * .10, -t * .28)); let f = fbm(p * 2.4 + n * 2.6 + vec2f(-t * .12, 0.));
    return (duo(false) * smoothstep(.42, .68, f) + duo(true) * smoothstep(.52, .30, f) + vec3f(1., .9, .8) * .25 * exp(-pow((f - .5) / .02, 2.))) * (.4 + 1.2 * kick() + shock);
}
fn pyramid(q: vec2f, on: vec3f, more: vec3f, tone: f32, heat: f32) -> vec3f {
    let g = go(); let x = abs(q.x - TOP.x); let v = (q.y - TOP.y) / 262.;
    var c = on * .16 + tone * FLAME * heat * .9 + tone * .012;
    if (x > 247. && x < 312.) { // towers: two level meters
        let e = level(.05 + .4 * f32(q.x > TOP.x)); let up = (480. - q.y) / 240.;
        return c + more * (.4 + 1.3 * kick()) + tone * mix(duo(true), duo(false), up) * (.12 + 1.5 * smoothstep(.03, -.03, up - e * 1.05) + 1.4 * boom(1.)) * 1.3;
    }
    // Bulbs run along the edges.
    let lum = dot(more, vec3f(.4, .4, .2)); let k = u32(floor(v * 21.) + 64.);
    let run = mix(.8, .2 + 1.9 * exp(-after(4u) * .7) * f32((k + 1024u - tick(4u) % 1024u) % 3u == 0u), g) + 1.5 * boom(1.);
    // The open front: a big screen, trusses beside it.
    let open_ = window(q, vec2f(637., 374.), vec2f(1026., 499.), 3.) * smoothstep(0., 3., 390. - (374. - q.y) * -.60 - abs(q.x - 831.) - 268. + (q.y - 374.) * 1.2);
    if (q.y > 366. && q.y < 502. && x < 118. + (q.y - 374.) * .62) {
        let screen = window(q, vec2f(716., 388.), vec2f(948., 490.), 2.);
        let wall = tone * mix(duo(true), duo(false), smoothstep(110., 190., x)) * (.25 + 1.3 * kick() + 1.3 * boom(1.)) * 1.4;
        // Lamps in the roof of the stage shine down through haze.
        var cone = 0.; for (var i = 0; i < 6; i++) { cone += ray(vec2f(q.x - 734. - 39. * f32(i), q.y - 378.), PI + .35 * sin(trip() * .9 + f32(i) * 1.3), 1.8, .10); }
        return c * .5 + wall + graphics(q, true) * screen * 1.25 + mix(duo(false), duo(true), .5 + .5 * sin(q.x * .02)) * cone * (.10 + .5 * kick() + .4 * boom(1.)) + more * .5;
    }
    let cloth = smoothstep(.02, .10, tone) * smoothstep(505., 480., q.y);
    c += tone * (painted(q) * 2.8 + mix(duo(false), duo(true), clamp(v, 0., 1.)) * 1.5 * boom(.7)) * cloth * mix(.55 + .3 * now(), 1., g);
    return c + more * mix(vec3f(1.), vec3f(1.2, .9, .7), g) * mix(.8, run, step(.05, lum)) * 1.1;
}
fn window(q: vec2f, a: vec2f, b: vec2f, soft_: f32) -> f32 { let d = min(q - a, b - q); return smoothstep(0., soft_, d.x) * smoothstep(0., soft_, d.y); }
// The wind moves the cloth, more so far from the pole; the bass is a gust.
fn wind(q: vec2f) -> vec2f {
    let w = textureSampleLevel(ids, linear, q / PIC, 0.).b * 140.;
    if (w < 1.) { return q; }
    let a = w * .085 - frame.time * 4.6 + q.y * .021; let much = min(w, 70.) / 70.;
    return q + vec2f(sin(a * .8 + 1.) * 4., sin(a) * 9. + 2. * sin(a * 2.3)) * much * (.55 + .5 * now() + .8 * kick() + .7 * boom(1.));
}
fn show(q0: vec2f) -> vec3f {
    let q = wind(q0);
    let on = pic(lit, q); let off = pic(dark, q); let white = pic(accent, q);
    let who = textureSampleLevel(stage, linear, q / PIC, 0.).rgb;
    let what = textureSampleLevel(parts, linear, q / PIC, 0.).rgb;
    let t = frame.time; let x = abs(q.x - 837.); let heat = warmth(q); let g = go();
    let more = max(on - off * .5, vec3f(0.)); let tone = dot(white, vec3f(.3, .55, .15));
    let rest = clamp(1. - who.r - who.g - who.b - what.r - what.g - what.b, 0., 1.);
    let one = duo(false); let two = duo(true); let color = mix(one, two, smoothstep(150., 620., x));
    var c = vec3f(0.);
    if (rest > .01) { // hay, bar, poles
        let own = noise(vec2f(t * 4., floor(q.x / 60.) * 7. + floor(q.y / 90.) * 13.)) - .5;
        c = more * (.52 + .22 * now() + .16 * kick() + .28 * own) + off * (vec3f(.06, .06, .10) + FLAME * heat * 2.2 + mix(one, two, smoothstep(450., 800., x)) * (.05 + .14 * now() + 1.0 * kick() * g + 1.4 * boom(1.4)));
    }
    if (what.g > .01) {
        // The more the song sings, the more stars; on the drop the sky is full of them.
        let starry = clamp(max(boom(.13) * 1.1, .10 + .30 * now() * g), 0., 1.);
        var stars = vec3f(0.);
        for (var i = 0; i < 2; i++) {
            let size_ = select(11., 27., i == 1); let id = floor(q / size_ + f32(i) * 40.); let h = hash(id); let p = (.06 + .88 * vec2f(hash(id + 4.), hash(id + 9.)));
            let o = (fract(q / size_ + f32(i) * 40.) - p) * size_; let show_ = smoothstep(1. - starry * .56, 1. - starry * .56 + .06, h) * mix(.25, 1.5, pow(hash(id + 12.), 3.));
            let blink = .35 + .65 * pow(.5 + .5 * sin(t * (2. + 5. * hash(id + 2.)) + h * 90.), 2.) + 1.2 * kick() * step(.5, hash(id + f32(beats() % 64u)));
            let shape = exp(-dot(o, o) * select(1.1, .24, i == 1)) + f32(i) * .5 * (exp(-abs(o.x) * 1.8 - abs(o.y) * .30) + exp(-abs(o.y) * 1.8 - abs(o.x) * .30));
            stars += mix(vec3f(.75, .85, 1.), mix(one, two, step(.5, hash(id + 6.))) + .25, .25 + .3 * f32(i)) * shape * show_ * blink;
        }
        let haze = color * exp(-length((q - vec2f(829., 280.)) * vec2f(.45, 1.)) / 80.) * (.02 + .08 * now() + .35 * kick() * g + .6 * boom(1.));
        c += (on * (.62 + .25 * now() + .30 * bass() * g) + stars * (.45 + .4 * now() + 1.2 * boom(.3)) * smoothstep(330., 230., q.y) + haze) * what.g;
    }
    if (what.b > .01) { // hills with their village, tents, stones
        let n = u32(textureLoad(ids, vec2i(clamp(q, vec2f(0.), PIC - 1.)), 0).r * 255. + .5);
        let id = floor(q / 9.); let blink = mix(.8, .25 + 1.5 * step(.62, hash(id + f32(tick(2u) % 128u))), g) + 1.6 * boom(1.);
        let tents = smoothstep(395., 425., q.y);
        var s = more * mix(blink, .5 + .5 * now() + .5 * kick(), tents) + off * .35 + tone * color * (.4 + 1.6 * kick() * g + 1.6 * boom(1.)) * mix(2.2, .9, tents) + tone * FLAME * heat;
        if (n >= 100u) { // every stone is a note
            let k = n - 100u; let e = level(f32(k) / 8.); let up = clamp((525. - q.y) / 110., 0., 1.); let l = look();
            var v = .15 + 1.6 * e * smoothstep(.12, -.10, up - .15 - e);
            if (l == 1u) { v = .10 + 1.7 * exp(-after(2u) * 1.1) * f32((k + 64u - tick(2u) % 64u) % 4u == 0u); } else if (l == 3u) { v = .12 + 1.6 * exp(-after(4u) * .9) * step(.55, hash(vec2f(f32(k), f32(tick(4u) % 256u)))); }
            v = mix(.35 + .6 * e, v, g) + 1.5 * boom(1.);
            s = off * .2 + tone * (mix(one, two, step(.5, fract(f32(k) * .5))) * v * 1.9 + .02) + tone * FLAME * heat;
        }
        c += s * what.b;
    }
    if (who.r > .01) { // flags: their own bright cloth, lit one after the other
        let n = u32(textureLoad(ids, vec2i(clamp(q, vec2f(0.), PIC - 1.)), 0).r * 255. + .5); let f = f32(n % 13u); let l = look();
        let cloth = off / max(max(off.r, max(off.g, off.b)), .004); let dye = cloth * cloth;
        var v = .30 + 1.3 * kick();
        if (l == 1u) { v = .15 + 1.5 * exp(-pow((f - 13. + since() * 30.) / 2.5, 2.)) + .4 * kick(); } else if (l == 2u) { v = .15 + 1.5 * exp(-after(4u) * .9) * f32((n + tick(4u)) % 3u == 0u); } else if (l == 3u) { v = .12 + 1.5 * level(f / 13.); }
        v = mix(.42 + .3 * now(), v, g) + 1.3 * boom(1.2);
        c += (dye * tone * (v * 1.25 + heat * .4) + tone * color * .30 * v + off * .2) * who.r;
    }
    if (who.g > .01) { // the spider of scrap metal
        let o = q - vec2f(1457., 421.); let r = length(o); let eye = exp(-r * r / 210.);
        let run = mix(.6, .25 + 1.8 * pow(.5 + .5 * cos(r * .055 - trip() * 4.), 4.), g) + 1.2 * boom(1.);
        let metal = vec3f(1., .40, .14) * tone;
        c += (metal * (.14 + .14 * now() + .4 * kick() + heat * 2.2) + more * run + tone * one * (.12 + .9 * kick() * g + boom(1.)) * smoothstep(40., 110., r)
            + dot(more, vec3f(.4)) * two * run * smoothstep(40., 90., r) * 1.4 + eye * vec3f(1., .28, .04) * (.5 + 1.8 * bass() * (.5 + kick()) + 2. * boom(.7))) * who.g;
    }
    if (who.b > .01) { c += pyramid(q, on, more, tone, heat) * who.b; }
    return c;
}
// Drizzle in the quiet parts, as in every good year. The bass drives it away.
fn wet() -> f32 { return (1. - go()) * smoothstep(2., 5., drop()); }
fn rain(q: vec2f) -> f32 {
    let w = wet(); if (w < .02) { return 0.; }
    var v = 0.;
    for (var i = 0; i < 2; i++) {
        let f = f32(i); let size_ = vec2f(mix(13., 7., f), mix(210., 130., f)); let p = vec2f(q.x + q.y * .07, q.y);
        let col = floor(p.x / size_.x); let h = hash(vec2f(col, 3. + f)); let y = p.y / size_.y - frame.time * mix(5.2, 6.4, h) + h * 17.;
        let drop_ = hash(vec2f(col, floor(y))); let u = fract(y);
        v += exp(-pow((fract(p.x / size_.x) - .2 - .6 * drop_) * size_.x / .60, 2.)) * smoothstep(.72, .95, u) * smoothstep(1., .98, u) * step(.62, drop_) * mix(1., .55, f);
    }
    return v * w * .55;
}

// --- beams and lasers in the haze ---
fn ray(o: vec2f, a: f32, w0: f32, open: f32) -> f32 { // a cone of light from the origin, a is the angle from straight up
    let d = vec2f(sin(a), -cos(a));
    let far = dot(o, d);
    if (far <= 0.) { return 0.; }
    let g = (o.x * d.y - o.y * d.x) / (w0 + open * far);
    if (abs(g) > 2.2) { return 0.; }
    return (exp(-g * g * 1.6) * .45 + exp(-g * g * 9.) * .75) * smoothstep(0., 10., far) * w0 / (w0 + open * far * .55);
}
// Where a lamp looks: every beat somewhere else, and there in a tenth of a second.
fn aim(i: f32, side: f32, n: u32, l: u32) -> f32 {
    let odd = f32((u32(i) + n) % 2u); let wild = hash(vec2f(i * 1.7, f32(n % 113u))) - .5;
    if (l == 0u) { return side * mix(.10, .85, odd); }
    if (l == 1u) { return (f32(n % 4u) - 1.5) * .42 + side * .05 * i; }
    if (l == 2u) { return wild * 1.7; }
    return side * (.75 - .26 * i * select(-.4, 1., odd > .5));
}
fn aiming(i: f32, side: f32) -> f32 {
    let n = beats(); let l = look();
    return mix(aim(i, side, n + 511u, l), aim(i, side, n, l), smoothstep(0., .13, since())) + .10 * sin(trip() * 1.1 + i * 2.) * side;
}
// Which lamps burn: all on the beat, every other one, a run, or wild flicker.
fn lamp(i: u32, l: u32) -> f32 {
    let g = go();
    var v = 0.;
    if (l == 0u) { v = .25 + 1.5 * kick(); }
    else if (l == 1u) { v = select(.0, 1.25 * exp(-after(2u) * 1.2), (i + tick(2u)) % 2u == 0u); }
    else if (l == 2u) { v = select(.05, 1.5 * exp(-after(4u) * .8), (i + tick(4u)) % 4u == 0u); }
    else { v = select(.10, 1.3 * exp(-after(4u) * 1.5), hash(vec2f(f32(i), f32(tick(4u) % 256u))) > .55); }
    return mix(.22, v, g) + 1.3 * boom(1.1);
}
fn roof(i: u32) -> vec2f { return vec2f(837. - 8., 218.); }
fn beams(q: vec2f, solid: f32) -> vec3f {
    let l = look(); let g = go();
    let white = vec3f(1.) * (.18 * boom(2.5) + .02 * kick());
    let ca = duo(false) + white; let cb = duo(true) + white;
    let x = q.x - 837.; let side = select(-1., 1., x > 0.);
    var c = vec3f(0.);
    // The fan from the top of the pyramid.
    if (q.y < 236.) {
        for (var i = 0u; i < 12u; i++) {
            let sd = select(1., -1., i < 6u); let f = roof(i % 6u);
            let o = q - f;
            let slow = sd * (.10 + .20 * f32(i % 6u)) + .06 * sin(trip() * .3);
            let v = ray(o, mix(slow, slow * (.55 + .45 * cos(trip() * .8)) + .55 * aiming(f32(i % 6u), sd), g), 3., .075) * 1.4 + exp(-dot(o, o) / 22.) * 1.6;
            if (v < .001) { continue; }
            c += select(ca, cb, i % 2u == 1u) * v * lamp(i, l) * (1. - solid * .8);
        }
    }
    // From the two towers.
    if (g > .02 && q.y < 250.) {
        for (var i = 0u; i < 8u; i++) {
            let sd = select(-1., 1., i > 3u); let k = f32(i % 4u); let o = vec2f(x - sd * (246. + 14. * k) + 6., q.y - 238.);
            let v = ray(o, aiming(k, sd) * .7, 3.6, .042) * .70 + exp(-dot(o, o) / 30.) * 1.6;
            if (v < .001) { continue; }
            c += select(cb, ca, i % 2u == 1u) * v * lamp(i + 3u, (l + 1u) % 4u) * g * (1. - solid * .8);
        }
    }
    // From the trusses down over the field.
    if (g > .02 && q.y > 350. && q.y < 800.) {
        for (var i = 0u; i < 5u; i++) {
            let k = f32(i); let hang = vec2f(40. + 26. * k, 352.);
            let o = vec2f(x * side - hang.x, q.y - hang.y);
            let a = -PI + 1.25 - .17 * k + .42 * sin(trip() * .9 + k * .7 + side * .8) * select(1., -1., l % 2u == 0u);
            let v = lamp(i + select(0u, 2u, side > 0.), (l + 2u) % 4u) * g;
            c += select(ca, cb, (i % 2u == 1u) == (side > 0.)) * (ray(o, a, 2.6, .075) * .95 + exp(-dot(o, o) / 30.) * 1.4) * v * smoothstep(800., 560., q.y);
        }
    }
    return c * (.30 + 1.1 * fbm(q * vec2f(.006, .008) + vec2f(frame.time * .12, frame.time * .08)));
}
// Cold smoke shot straight up: at the drop, and at the start of every sixteen beats.
fn cryo_time() -> f32 { return min(drop(), select(9., since() + state(30u) * f32(beats() % 16u), go() > .5 && (beats() / 16u) % 2u == 1u)); }
fn cryo(q: vec2f) -> f32 {
    let s = cryo_time();
    if (s > 2.4 || q.y > 502.) { return 0.; }
    let x = abs(q.x - 837.);
    var d = 0.;
    for (var i = 0; i < 3; i++) {
        let up = 500. - q.y;
        let top = 250. * (1. - exp(-s * 4.2));
        let wide = 4. + up * .13 + 12. * s;
        let o = (x - 226. - 60. * f32(i) * (1. + .1 * f32(i)) - (noise(vec2f(up * .02 - s * 7., f32(i) * 5.)) - .5) * up * .16) / wide;
        let puff = fbm(vec2f(x * .035 + f32(i) * 9., up * .028 - s * 11.));
        d += exp(-o * o * 1.6) * smoothstep(.22, .62, puff + .22 * exp(-o * o)) * smoothstep(top, top * .55, up) * smoothstep(up * .0035 + .95, up * .0015 + .25, s - up * .0016);
    }
    return clamp(d, 0., 1.) * smoothstep(0., .04, s);
}
fn lasers(q: vec2f) -> vec3f { // two fans of thin lines from the towers of the stage
    let p = (beats() / 16u) % 4u;
    let v = go() * (.35 + 1.0 * kick() + 1.2 * boom(.8)) * f32(p < 9u);
    if (v < .01) { return vec3f(0.); }
    var c = vec3f(0.);
    for (var i = 0; i < 2; i++) {
        let side = select(1., -1., i == 0);
        let o = (q - vec2f(831. + side * 285., 262.)) * vec2f(side, -1.);
        let r = length(o);
        if (o.x < 2.) { continue; }
        let mid = .30 + .30 * sin(trip() * 1.4 + f32(i) * PI);
        let gap = .030 + .060 * (.5 + .5 * sin(trip() * 1.1)) + .03 * kick();
        let a = atan2(o.y, o.x) - mid;
        let n = clamp(round(a / gap), -4., 4.);
        let d = (a - n * gap) * r;
        let on = select(1., .15, (u32(n + 8.) + tick(4u)) % 3u != 0u);
        c += (duo(true) + .008) * (exp(-d * d * 1.1) * .85 + exp(-d * d * .08) * .10) * on * smoothstep(0., 20., r) * exp(-r / 700.) * (.5 + .8 * noise(q * .03 + frame.time * .9));
    }
    return c * v;
}
fn mirror(q: vec2f) -> vec3f { let g = textureSampleLevel(glow2, linear, q / PIC, 0.).rgb / 5.; return g * smoothstep(-.02, .30, max(g.r, max(g.g, g.b))) * 1.25; } // the picture before this one, softened
fn field(q: vec2f) -> vec3f {
    let off = pic(dark, q); let on = pic(lit, q); let t = frame.time; let g = go();
    let blade = dot(off, vec3f(.4, .5, .1)) * 15.; // how bright this bit of grass is
    let puddle = textureSampleLevel(ids, linear, q / PIC, 0.).g;
    let deep = max(q.y - 505., 20.); let z = 300. / deep;
    let p = vec2f((q.x - 837.) / 420. * z, z); // the lawn from above
    var c = off * vec3f(.10, .13, .10) + on * .16 + blade * FLAME * warmth(q) * .35;
    // Light of the screens and lamps falls on the grass in front of the stage.
    let x = q.x - 837.;
    c += blade * mix(duo(false), duo(true), smoothstep(60., 420., abs(x))) * exp(-(q.y - FOOT) / 95.) * exp(-x * x / 150000.) * (.12 + .3 * now() + 1.2 * kick() + 1.5 * boom(1.));
    // Moving lamps draw patterns on the lawn, and jump with the beams.
    let n = beats(); let e = smoothstep(0., .16, since());
    for (var i = 0; i < 6; i++) {
        let k = f32(i); let w0 = vec2f(hash(vec2f(k, f32((n + 510u) % 128u))), hash(vec2f(k + 9., f32((n + 510u) % 128u)))); let w1 = vec2f(hash(vec2f(k, f32((n + 511u) % 128u))), hash(vec2f(k + 9., f32((n + 511u) % 128u))));
        var w = mix(w0, w1, e); w = mix(vec2f(.5 + .4 * sin(trip() * .5 + k * 2.1), .5 + .4 * cos(trip() * .37 + k * 1.7)), w, g);
        let at = vec2f((w.x - .5) * 2.6 + (k - 2.5) * .25, .85 + 2.3 * w.y); let o = (p - at) * vec2f(1., .62) / .36; let d = length(o);
        if (d > 1.25) { continue; }
        let a = atan2(o.y, o.x) + trip() * .8 * select(-1., 1., i % 2 == 0);
        let gobo = .35 + .9 * smoothstep(-.2, .3, sin(a * 6.) * sin(d * 9. - trip() * 2.));
        c += blade * duo(i % 2 == 1) * smoothstep(1.2, .8, d) * gobo * (.12 + .25 * now() + g * (.35 + 1.0 * kick()) + boom(1.)) * 1.2;
    }
    // Rings run to the viewer on the beat.
    let r = length(p - vec2f(0., 7.)) / 6.4; let s = since();
    c += blade * duo(false) * (exp(-pow((r - s * 2.2) / .06, 2.)) * exp(-s * 1.6) * g + 2.2 * exp(-pow((r - drop() * 1.0) / .12, 2.)) * boom(.8));
    // Water mirrors stage, sky and fire; wet grass a little of it.
    let down = q.y - FOOT; let a = noise(vec2f(q.x * .05 + t * .6, q.y * .30 - t * 1.1)) - .5; let f = noise(vec2f(q.x * .16 - t, q.y * .8 - t * 1.7)) - .5;
    var bob = 0.; // rings of the drops
    if (wet() > .02 && puddle > .05) { let cell = vec2f(46., 17.); let id = floor(q / cell); let h = hash(id + floor(t * 1.6 + hash(id) * 7.)); let age = fract(t * 1.6 + hash(id) * 7.); let d = length((fract(q / cell) - .5) * vec2f(1., 1.)) * 2.; bob = wet() * step(.45, h) * exp(-pow((d - age * .9) / .10, 2.)) * (1. - age); }
    let look_ = vec2f(q.x + (a * 9. + f * 5.) * (.5 + down * .006), FOOT - 22. - down * 1.12 + a * 14. + f * 8. + bob * 26.);
    var m = vec3f(0.);
    for (var i = -1; i <= 1; i++) { m += mirror(vec2f(look_.x, clamp(look_.y + f32(i) * (5. + down * .03), 4., FOOT - 24.))) * (2. - abs(f32(i))); }
    m *= .25;
    c += m * blade * .10;
    c = mix(c, m * (.95 + .5 * f) * .85 + off * .10 + on * .06 + bob * vec3f(.10, .12, .16), puddle);
    return c;
}
@fragment fn draw(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let q = at.xy / frame.size * PIC;
    let what = textureSampleLevel(parts, linear, q / PIC, 0.);
    var c = vec3f(0.);
    if (what.r < .99) { c = show(q); }
    if (what.r > .01) { c = mix(c, field(q), what.r); }
    let who = textureSampleLevel(stage, linear, q / PIC, 0.).rgb;
    // Mist on the field.
    let m = fbm(vec2f(q.x * .006 + frame.time * .05, q.y * .013 - frame.time * .04));
    let x = abs(q.x - 837.);
    c += mix(duo(false), duo(true), smoothstep(100., 600., x)) * smoothstep(.35, .85, m) * exp(-pow((q.y - 505.) / 30., 2.)) * smoothstep(620., 420., x) * (.03 + .06 * now() + .30 * kick() + .6 * boom(1.)) * (1. - .6 * what.r);
    c += beams(q, max(who.r, max(who.g, who.b)));
    if (q.y < 420. && x > 282.) { c += lasers(q) * .8 * (1. - .8 * max(who.g, who.r)); }
    let fog = cryo(q);
    if (fog > .003) { c = mix(c, (vec3f(.10, .12, .16) + mix(duo(false), duo(true), smoothstep(250., 500., x)) * .60 + FLAME * warmth(q) * .5) * (.55 + .5 * boom(1.2) + .5 * kick()), fog * .62); }
    var heat = textureSampleLevel(fire, linear, q / PIC, 0.);
    if (heat.x > .01) { // tongues with gaps
        let t = frame.time; let a = noise(vec2f(q.x / 11., q.y / 26. + t * 9.)) * .6 + noise(vec2f(q.x / 5., q.y / 12. + t * 14.)) * .4;
        heat.x *= smoothstep(.08, .62, a + min(heat.x, 1.6) * .16) * 1.25;
    }
    c = c * exp(-heat.x * .6) + glowing(heat.rg) + (duo(false) + .10) * heat.b + (duo(true) + .10) * heat.a;
    c += rain(q) * (vec3f(.16, .19, .25) + mix(duo(false), duo(true), smoothstep(200., 700., x)) * .10);
    c *= master();
    if (master() < .9) { c += pic(lit, q) * (what.g + what.b) * (1. - master()) * .8; } // the pyramid stands black in front of the last light
    c += vec3f(.75, .85, 1.) * .05 * boom(5.);
    let gray = dot(c, vec3f(.3, .5, .2));
    c = max(mix(vec3f(gray), c, 1.22), vec3f(0.)) * (1.02 - .30 * boom(.9) - .12 * kick() * go());
    return vec4f(c, 1.);
}
