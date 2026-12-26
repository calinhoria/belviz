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


// A desert festival at dusk, before the gates open. The place is three pictures: lamps on, all lamps off, and only white
// lamps on palms, stage and mountains, which get their colors here. Flames, sparks, shells, paper and drones are a
// simulation; the Ferris wheel, the light in the tower, screens, beams, lasers and light on the lawn are computed.
struct Bit { move_: vec4f, life: vec4f } // place and speed; age, length of life, kind
@group(1) @binding(10) var lit: texture_2d<f32>;
@group(1) @binding(11) var dark: texture_2d<f32>;
@group(1) @binding(12) var accent: texture_2d<f32>;
@group(1) @binding(13) var parts: texture_2d<f32>; // lawn, sky, mountains
@group(1) @binding(14) var stage: texture_2d<f32>; // tower, balloons and lotus; palms; stage
@group(1) @binding(20) var<storage, read_write> bits: array<Bit>;
@group(1) @binding(21) var<storage, read> bits_read: array<Bit>;
@group(1) @binding(22) var fire: texture_2d<f32>;  // heat, sparks, two colors of paper and shells
@group(1) @binding(23) var ids: texture_2d<f32>;   // number of the palm, screens, height in the palm
const PIC = vec2f(1672., 941.);
const FOOT = 546.;  // where the stage meets the lawn
const VIOLET = vec3f(.36, .02, 1.);
const AQUA = vec3f(.0, .72, .72);
const SUN = vec3f(1., .30, .02);
const ROSE = vec3f(1., .02, .38);
const BLUE = vec3f(.0, .22, 1.);
const LIME = vec3f(.22, .85, .03);
const FLAME = vec3f(1., .34, .055);
fn linear_of(c: vec3f) -> vec3f { return c * (c * (c * .305306 + .682171) + .012523); }
fn pic(t: texture_2d<f32>, q: vec2f) -> vec3f { return linear_of(textureSampleLevel(t, linear, q / PIC, 0.).rgb); }
// How far the new colors have come; it has its own clock, so that the next beat does not cut it short.
fn change() -> f32 { return smoothstep(0., .9, state(29u)); }


fn duo_of(k: u32, second: bool) -> vec3f { // two colors at a time, other two every sixteen beats
    let p = k % 4u;
    if (second) { return select(select(select(VIOLET, BLUE, p == 2u), VIOLET, p == 1u), AQUA, p == 0u); }
    return select(select(select(LIME, ROSE, p == 2u), SUN, p == 1u), ROSE, p == 0u);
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


fn flame_x(k: u32) -> f32 { let i = k % 6u; return select(select(select(select(select(986., 686., i == 4u), 951., i == 3u), 722., i == 2u), 1005., i == 1u), 668., i == 0u); }
fn flame_y(k: u32) -> f32 { return select(531., 364., k > 3u); }
fn jet_x(k: u32) -> f32 { let i = k % 8u; return select(select(select(select(select(select(select(1178., 1118., i == 6u), 1061., i == 5u), 927., i == 4u), 746., i == 3u), 612., i == 2u), 556., i == 1u), 496., i == 0u); }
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
const DRONES = vec2f(837., 170.);
// Seven hundred drones draw a new picture in the sky every sixteen beats.
fn drone(j: u32) -> vec2f {
    let u = f32(j) / 704.; let a = u * TAU; let k = (beats() / 16u) % 5u; let row = f32(j % 4u);
    var p = vec2f(0.);
    if (k == 0u) { // a globe that turns
        let y = 1. - 2. * (floor(u * 11.) + .5) / 11.; let w = sqrt(1. - y * y); let b = fract(u * 11.) * TAU + trip() * .5;
        p = vec2f(cos(b) * w, y * .94 + sin(b) * w * .28);
    } else if (k == 1u) { // hearts that beat
        let s = sin(a * 4.); let z = 1. - .24 * row; let c = a * 4.;
        p = vec2f(16. * s * s * s, 13. * cos(c) - 5. * cos(2. * c) - 2. * cos(3. * c) - cos(4. * c)) / 16. * z * (1. + .16 * kick()) + vec2f(0., .10);
    } else if (k == 2u) { // a butterfly
        let c = a * 2.; let m = exp(sin(c)) - 2. * cos(4. * c) + pow(sin((2. * c - PI) / 24.), 5.);
        let flap = 1.12 + .30 * cos(trip() * 2.2);
        p = vec2f(sin(c) * flap, cos(c)) * m * .32 * (1. - .16 * row) + vec2f(0., -.12);
    } else if (k == 3u) { // a sun, its rays are the notes
        let ray_ = floor(u * 32.); let e = fract(u * 32.); let c = ray_ / 32. * TAU + trip() * .12;
        let l = level(abs(fract(ray_ / 32.) * 2. - 1.) * .85);
        p = select(vec2f(sin(c), cos(c)) * (.52 + e * (.10 + .55 * l * l)), vec2f(sin(e * TAU / 4. + c * 8.), cos(e * TAU / 4. + c * 8.)) * .42, u32(ray_) % 4u == 0u);
    } else { // a wave
        let x = fract(u * 8.) * 2. - 1.; let line_ = floor(u * 8.) / 7. * 2. - 1.;
        p = vec2f(x * 1.75, line_ * .5 + .26 * sin(x * 4. - trip() * 1.6 + line_ * 1.2) * (.4 + level(abs(x) * .8)));
    }
    return DRONES + vec2f(p.x, -p.y) * 118.;
}
@compute @workgroup_size(64) fn blaze(@builtin(global_invocation_id) id: vec3u) {
    let i = id.x;
    let dt = min(frame.motion.x, .04);
    if (i >= BITS || dt <= 0.) { return; }
    seed = pcg(i ^ (bitcast<u32>(frame.time) * 31u));
    var b = bits[i];
    let n = i % 64u;
    let t = frame.time;
    if (b.life.y == 0.) { b.life = vec4f(0., .02 + rnd() * .9, 3., 0.); b.move_ = vec4f(-900., 0., 0., 0.); }
    if (n >= 54u && n < 60u) { // six shells burst over the mountains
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
    if (n == 63u) { // the drones fly from picture to picture
        b.life = vec4f(0., 1., 6., f32(i / 64u % 3u == 0u));
        let to = drone(i / 64u); let from_ = b.move_.xy; var v = b.move_.zw;
        if (from_.x < -800.) { b.move_ = vec4f(to, 0., 0.); bits[i] = b; return; }
        v += ((to - from_) * 14. - v * 5.5) * dt;
        if (drop() < .12) { let o = from_ - DRONES; v += (o / max(length(o), 20.) * 420. + (vec2f(rnd(), rnd()) - .5) * 260.) * dt * 9.; }
        b.move_ = vec4f(from_ + v * dt, v); bits[i] = b; return;
    }
    if (n >= 60u && drop() < .25 && (b.life.z != 5. || b.life.x > 1.)) { // confetti from four cannons
        let k = (i / 64u) % 4u; let side = select(-1., 1., k % 2u == 0u); let far = select(262., 560., k > 1u);
        let v = 420. + 900. * rnd(); let a = (rnd() - .5) * 1.0 - side * .14;
        b.move_ = vec4f(837. + side * far, 540., sin(a) * v, -cos(a) * v);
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
                let a = (rnd() + rnd() - 1.) * .17; let v = (190. + 520. * sqrt(rnd())) * f;
                b.move_ = vec4f(jet_x(k) + (rnd() - .5) * 3., 545., sin(a) * v, -cos(a) * v);
                b.life.y = .18 + .50 * rnd(); b.life.z = 1.; b.life.w = .5 + rnd();
            } else { b.move_.x = -900.; b.life.y = .03 + .05 * rnd(); b.life.z = 3.; }
        } else { // a little dust of the desert in the light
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
    } else if (b.life.z == 6.) {
        wide = 1.12; long = 1.12;
        let v = (.85 + .7 * kick()) * mix(1., .55, go()) * smoothstep(.0, .5, now() + .35) * smoothstep(335., 300., b.move_.y);
        out.heat = vec4f(0., v * .22, v * (1. - b.life.w) * 1.5, v * b.life.w * 1.5);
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
    for (var k = 0u; k < 8u; k++) { let o = (q - vec2f(jet_x(k), 505.)) / 70.; sum += jet(k) * .28 / (1. + dot(o, o)); }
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
    let o = (q - vec2f(832., 480.)) * vec2f(1., 1.1) * 1.7;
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
        let x = abs(q.x - 837.); let n = floor(x / 10.); let foot = 520.;
        let y = (foot - q.y) / 78.; let v = level(clamp(n * 10. / 215., 0., 1.) * .9 + .02);
        return mix(duo(false), duo(true), clamp(y, 0., 1.)) * smoothstep(.02, -.02, y - v * v * 1.05) * step(.2, fract(x / 10.)) * step(.22, fract((foot - q.y) / 6.)) * (.5 + 1.1 * go() + .8 * kick());
    }
    return aurora((q - vec2f(832., 520.)) * 1.5 + vec2f(837., 520.), 520., 130.) * (.25 + 1.5 * kick() + 1.2 * boom(1.2)) * 1.5;
}
// How palms and mountains are lit: a ring from the stage on the beat, the two halves in turn, a run of columns, or the notes.
fn wash(k: u32, q: vec2f) -> f32 {
    let r = length((q - vec2f(837., 450.)) * vec2f(1., 1.)) / 720.;
    let s = since(); let b = beats();
    let shock = 2.0 * exp(-pow((r - drop() * 1.1) / .16, 2.)) * smoothstep(1.6, .8, drop());
    if (k == 0u) { return 1.7 * exp(-pow((r - s * 2.8) / .22, 2.)) * smoothstep(0., .03, s) * exp(-s * 1.2) + shock; }
    if (k == 1u) { let mine = (q.x > 837.) == (b % 2u == 0u); return select(.03, 1.4 * exp(-s * 4.0), mine) + shock; }
    if (k == 2u) { let n = floor(abs(q.x - 837.) / 82.); let h = (u32(n) + 8u * 64u - tick(4u) % 8u) % 4u; return select(.03, 1.6 * exp(-after(4u) * 1.3), h == 0u) + shock; }
    // The notes climb the walls.
    let x = abs(q.x - 837.) / 700.; let up = (570. - q.y) / 420.; let v = level(clamp(x, 0., 1.) * .9);
    return 1.5 * smoothstep(.08, -.10, up - v * 1.05) * (.4 + .9 * kick()) + shock;
}
fn rainbow(h: f32) -> vec3f { let c = clamp(abs(fract(h + vec3f(1., .6667, .3333)) * 6. - 3.) - 1., vec3f(0.), vec3f(1.)); return c * c * (3. - 2. * c); }
// Every palm has a number: the light runs down the avenue, jumps, or climbs the trunks with the notes.
fn palm(q: vec2f, tone: f32) -> vec3f {
    let d = textureLoad(ids, vec2i(clamp(q, vec2f(0.), PIC - 1.)), 0);
    let n = u32(d.r * 255. + .5); if (n == 0u) { return vec3f(0.); }
    let right = n >= 32u; let k = (n - 1u) % 32u; let f = f32(k); let up = d.b; let l = look(); let s = since(); let b = beats();
    var v = 0.;
    if (l == 0u) { v = .12 + 1.7 * exp(-pow((f - 10. + s * 26.) / 2.2, 2.)) + .55 * kick(); } // from the stage to the viewer
    else if (l == 1u) { v = select(.06, 1.5 * exp(-s * 3.2), right == (b % 2u == 0u)); }
    else if (l == 2u) { v = select(.05, 1.7 * exp(-after(4u) * 1.1), (k + tick(4u)) % 3u == 0u); }
    else { let e = level(f * .10); v = 1.5 * smoothstep(.10, -.06, up - .10 - e * 1.15) * (.5 + .8 * kick()) + .05; }
    v = mix(.28 + .5 * level(f * .1), v, go()) + 1.9 * exp(-pow((f - 10. + drop() * 9.) / 1.6, 2.)) * smoothstep(2.4, 1.6, drop()) + 1.0 * boom(1.4);
    let c = mix(duo((k & 1u) == 1u), duo((k & 1u) == 0u), .10);
    return c * v * tone * mix(.75, 1.35, smoothstep(.70, .95, up)) * 1.7 + vec3f(tone * .02 * v);
}
// The tower of coloured glass: eight floors, the light winds up and jumps from pane to pane.
fn tower(q: vec2f, tone: f32, on: vec3f, off: vec3f) -> vec3f {
    let x = clamp((q.x - 1455.) / 65., -.999, .999); let a = asin(x);
    let y = (q.y - 250. - 13. * sqrt(1. - x * x)) / 34. + a * .16;
    let row = floor(y); let pane = floor(a * 3.2 + trip() * .35); let l = look(); let h = hash(vec2f(pane, row));
    var v = 0.;
    if (l == 0u) { v = .22 + 1.5 * f32((u32(row + 64.) + tick(2u)) % 3u == 0u) * exp(-after(2u) * .9) ; }
    else if (l == 1u) { v = .15 + 1.6 * kick(); }
    else if (l == 2u) { v = .12 + 1.7 * step(.60, hash(vec2f(h * 91., f32(tick(4u) % 512u)))) * exp(-after(4u) * .8); }
    else { v = .12 + 1.5 * smoothstep(.06, -.06, (8. - row) / 8.5 - level(abs(x) * .7) * 1.05); }
    v = mix(.55 + .35 * level(fract(row / 8.)), v, go()) + 1.3 * boom(1.1);
    let hue = row / 8.5 + .92 - mix(.03 * trip(), f32(tick(1u) % 64u) / 8.5, .0) + .12 * a;
    return rainbow(hue - trip() * .10) * tone * v * 1.9 + on * .16 * v + off * .1;
}
fn balloon(q: vec2f, tone: f32, on: vec3f) -> vec3f { // balloons breathe with the bass, the lotus opens its colors
    let lotus = q.x > 1195. && q.y > 420.;
    let c = select(vec2f(450., 435.), vec2f(1255., 505.), lotus);
    let a = atan2(q.x - c.x, c.y - q.y); let r = length(q - c);
    let n = floor(select((q.x - c.x) / 14. + trip() * .8, a * 4.2, lotus));
    let v = mix(.45 + .5 * bass(), .22 + 1.35 * kick() + .5 * f32((u32(n + 64.) + tick(2u)) % 2u == 0u), go()) + 1.2 * boom(1.);
    let tint = mix(duo(false), duo(true), step(.5, fract(n * .5 + .25)));
    return (tint * tone * 1.5 + on * .55) * v * mix(1.2, .7, clamp(r / 60., 0., 1.));
}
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
// Two mirror balls turn on the rugs.
fn ball(q: vec2f, on: vec3f, off: vec3f) -> vec4f {
    let right = q.x > 837.; let c = select(vec2f(107., 779.), vec2f(1587., 783.), right); let o = (q - c) / select(77., 80., right);
    let rr = dot(o, o);
    if (rr > 1. || q.y < 690. || (!right && q.x < 122. && q.y > 811.) || (right && q.x < 1520. && q.y > 752.) || (!right && q.x > 180. && q.y > 756.)) { return vec4f(0.); }
    let z = sqrt(1. - rr); let lat = asin(clamp(o.y * .97 + z * .24, -1., 1.)); let row = floor(lat / .165);
    let round_ = max(floor(cos((row + .5) * .165) * 38.), 3.); let lon = (atan2(o.x, z * .97 - o.y * .24) / TAU + trip() * .028) * round_;
    let id = vec2f(floor(lon), row + round_); let h = hash(id); let f = abs(vec2f(fract(lon), fract(lat / .165)) - .5);
    let tile = smoothstep(.5, .40, max(f.x, f.y));
    let look_ = o + (vec2f(h, hash(id + 7.)) - .5) * .55;
    // What a small mirror sees: sunset above, lawn below, lamps everywhere.
    var m = mix(vec3f(.20, .035, .05), vec3f(.02, .015, .09), smoothstep(.1, -.8, look_.y)) * smoothstep(.25, -.1, look_.y) + vec3f(.02, .025, .01);
    let lamp_ = pow(noise(look_ * 3.4 + vec2f(trip() * .5, h)), 3.) * 2.6;
    m += mix(duo(false), duo(true), step(.5, hash(id + 3.))) * lamp_ * (.25 + .5 * now() + 1.5 * kick() + 1.6 * boom(1.));
    m += vec3f(1., .9, .8) * step(.965, hash(id + f32(tick(4u) % 256u))) * exp(-after(4u) * 1.5) * (.6 + 2.0 * go());
    let edge = smoothstep(1., .93, sqrt(rr));
    return vec4f((m * (.25 + .85 * z) + off * .12) * tile + on * .06, edge);
}
// Balloon and lotus swell with the bass.
fn swell(q: vec2f) -> vec2f {
    let right = q.x > 837.; let c = select(vec2f(450., 440.), vec2f(1255., 505.), right); let o = q - c; let r = length(o);
    if (r > 84.) { return q; }
    return c + o * (1. - (.07 * kick() + .03 * bass() + .06 * boom(2.)) * smoothstep(84., 52., r));
}
fn show(q0: vec2f) -> vec3f {
    let q = swell(q0);
    let on = pic(lit, q); let off = pic(dark, q); let white = pic(accent, q);
    let who = textureSampleLevel(stage, linear, q / PIC, 0.).rgb;
    let what = textureSampleLevel(parts, linear, q / PIC, 0.).rgb;
    let t = frame.time; let x = abs(q.x - 837.); let heat = warmth(q); let g = go();
    let more = max(on - off * .4, vec3f(0.)); let tone = dot(white, vec3f(.3, .55, .15));
    let rest = clamp(1. - who.r - who.g - who.b - what.r - what.g - what.b, 0., 1.);
    let color = mix(duo(false), duo(true), smoothstep(150., 620., x));
    var c = vec3f(0.);
    if (rest > .01) { // lounges: candles burn calmly, the bulbs on the strings run
        let own = noise(vec2f(t * 4., floor(q.x / 60.) * 7. + floor(q.y / 90.) * 13.)) - .5;
        let bulb = select(0., 1., q.y < 470. && dot(on, vec3f(.4, .4, .2)) > .50);
        let n = u32(floor(x / 25.) + 64.);
        let run = mix(.7, .25 + 1.7 * exp(-after(2u) * .8) * f32((n + tick(2u)) % 3u == 0u), g) + 1.2 * boom(1.);
        c = more * mix(.58 + .22 * now() + .14 * kick() + .28 * own, run, bulb);
        c += off * (vec3f(.07, .06, .10) + FLAME * heat * 1.5 + mix(duo(false), duo(true), smoothstep(450., 800., x)) * (.06 + .16 * now() + 1.3 * kick() + 1.6 * boom(1.4)) * 1.5);
        let m = ball(q, on, off); c = mix(c, m.rgb, m.a);
    }
    // Sky: the last light of the sun breathes with the bass; behind it the glow of the stage.
    let back = clamp(what.g + what.b + who.g, 0., 1.);
    if (back > .01) {
        let dusk = on * vec3f(.92, 1.9, 1.) * (.50 + .30 * now() + .35 * bass() * g + .25 * boom(.8));
        let id = floor(q / 17.); let h = hash(id); let p = (id + .2 + .6 * vec2f(hash(id + 4.), hash(id + 9.))) * 17.;
        let star = vec3f(.8, .87, 1.) * step(.88, h) * exp(-dot(q - p, q - p) * 1.4) * (.22 + .16 * sin(t * (1. + 2. * h) + h * 90.)) * smoothstep(300., 60., q.y);
        let haze = mix(duo(false), duo(true), smoothstep(0., 300., x)) * exp(-length((q - vec2f(837., 350.)) * vec2f(.42, 1.)) / 75.) * (.03 + .10 * now() + .45 * kick() * g + .7 * boom(1.));
        var s = (dusk + star + haze) * what.g;
        // Light rolls over the ridges.
        let roll = .25 + 1.3 * pow(.5 + .5 * sin(x * .011 - trip() * 1.3 + q.y * .02), 2.);
        s += (on * .5 + tone * color * 7. * (roll * (.10 + .30 * now() + .9 * kick() * g) + wash(0u, q) * g * .8 + .8 * boom(1.)) + haze * .35) * what.b;
        if (x > 520. && x < 815. && q.x < 837.) { s += wheel(q) * (what.g + what.b); }
        s += (on * .8 + palm(q, tone)) * who.g + tone * FLAME * heat * who.g;
        c = c + s;
    }
    if (who.r > .01) { c += select(balloon(q, tone, on), tower(q, tone, on, off), q.x > 1380.) * who.r; }
    if (who.b > .01) {
        let screen = textureSampleLevel(ids, linear, q / PIC, 0.).g;
        var v = .10 + .15 * now() + g * (.25 + 1.1 * kick());
        if (look() == 2u) { v = .12 + 1.4 * g * exp(-after(4u) * 1.2) * f32((u32(x / 60.) + tick(4u)) % 2u == 0u); }
        let spot = dot(more, vec3f(.4, .2, .4)) * f32(1u + (u32(q.x / 13.) + tick(4u)) % 3u) * .5;
        var s = tone * color * 1.9 * (v + 1.3 * boom(1.1)) + tone * .03 + tone * FLAME * heat * 1.3 + (mix(color, vec3f(1.), .25) * spot * 5.) * (.3 + v + boom(1.));
        s = mix(s, graphics(q, true) * 1.35, screen);
        c += s * who.b;
    }
    return c;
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
fn roof(i: u32) -> vec2f { return vec2f(837. - 18. - 27. * f32(i), 376. - 1.5 * f32(5u - i)); }
fn beams(q: vec2f, solid: f32) -> vec3f {
    let l = look(); let g = go();
    let white = vec3f(1.) * (.18 * boom(2.5) + .02 * kick());
    let ca = duo(false) + white; let cb = duo(true) + white;
    let x = q.x - 837.; let side = select(-1., 1., x > 0.);
    var c = vec3f(0.);
    // From the roof of the stage into the sky.
    if (q.y < 380.) {
        for (var i = 0u; i < 12u; i++) {
            let sd = select(1., -1., i < 6u); let f = roof(i % 6u);
            let o = q - vec2f(837. + sd * (837. - f.x), f.y);
            let slow = sd * (.08 + .14 * f32(i % 6u)) + .2 * sin(trip() * .3 + f32(i));
            let v = ray(o, mix(slow, aiming(f32(i % 6u), sd), g), 3.2, .062) * 1.5 + exp(-dot(o, o) / 22.) * 1.6;
            if (v < .001) { continue; }
            c += select(ca, cb, i % 2u == 1u) * v * lamp(i, l) * (1. - solid * .75);
        }
    }
    // From behind the palms on both sides.
    if (g > .02 && q.y < 545.) {
        for (var i = 0u; i < 8u; i++) {
            let sd = select(-1., 1., i > 3u); let k = f32(i % 4u); let o = vec2f(x - sd * (300. + 78. * k), q.y - 540.);
            let v = ray(o, aiming(k, sd) * .7, 3.6, .042) * .70 + exp(-dot(o, o) / 30.) * 1.6;
            if (v < .001) { continue; }
            c += select(cb, ca, i % 2u == 1u) * v * lamp(i + 3u, (l + 1u) % 4u) * g * (1. - solid * .8);
        }
    }
    // From the towers of the stage down over the lawn.
    if (g > .02 && q.y > 330. && q.y < 800.) {
        for (var i = 0u; i < 5u; i++) {
            let k = f32(i); let hang = vec2f(60. + 38. * k, 392.);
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
    if (s > 2.4 || q.y > 546.) { return 0.; }
    let x = abs(q.x - 837.);
    var d = 0.;
    for (var i = 0; i < 3; i++) {
        let up = 545. - q.y;
        let top = 270. * (1. - exp(-s * 4.2));
        let wide = 4. + up * .13 + 12. * s;
        let o = (x - 128. - 82. * f32(i) * (1. + .35 * f32(i)) - (noise(vec2f(up * .02 - s * 7., f32(i) * 5.)) - .5) * up * .16) / wide;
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
        let o = (q - vec2f(837. + side * 148., 361.)) * vec2f(side, -1.);
        let r = length(o);
        if (o.x < 2.) { continue; }
        let mid = .62 + .34 * sin(trip() * 1.4 + f32(i) * PI);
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
fn lawn(q: vec2f) -> vec3f {
    let off = pic(dark, q); let on = pic(lit, q); let t = frame.time; let g = go();
    let blade = dot(off, vec3f(.4, .5, .1)) * 15.; // how bright this bit of grass is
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
    // Spots of the two mirror balls wander over the grass.
    for (var i = 0; i < 2; i++) {
        let side = select(-1., 1., i == 1); let o = p - vec2f(side * 1.95, 1.05); let far = length(o); let a = atan2(o.y, o.x) / TAU * 34. + side * trip() * .55;
        let u = vec2f(a, log(far + .1) * 5.6 + .5 * floor(a)); let m = fract(u) - .5; let h = hash(floor(u) + 40.);
        c += blade * mix(duo(h > .5), vec3f(1., .8, .6), .25) * exp(-dot(m, m) * 26.) * step(.35, h) * exp(-far * .55) * (.25 + .5 * now() + .8 * kick() + boom(1.)) * 1.6;
    }
    return c;
}
@fragment fn draw(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let q = at.xy / frame.size * PIC;
    let what = textureSampleLevel(parts, linear, q / PIC, 0.);
    var c = vec3f(0.);
    if (what.r < .99) { c = show(q); }
    if (what.r > .01) { c = mix(c, lawn(q), what.r); }
    let who = textureSampleLevel(stage, linear, q / PIC, 0.).rgb;
    // Coloured smoke at the foot of the stage.
    let m = fbm(vec2f(q.x * .006 + frame.time * .05, q.y * .013 - frame.time * .04));
    let x = abs(q.x - 837.);
    c += mix(duo(false), duo(true), smoothstep(100., 600., x)) * smoothstep(.35, .85, m) * exp(-pow((q.y - 536.) / 34., 2.)) * smoothstep(620., 420., x) * (.03 + .06 * now() + .30 * kick() + .6 * boom(1.)) * (1. - .6 * what.r);
    c += beams(q, max(who.r, max(who.g, who.b)));
    if (q.y < 420. && x > 148.) { c += lasers(q) * .8 * (1. - .7 * who.g); }
    let fog = cryo(q);
    if (fog > .003) { c = mix(c, (vec3f(.10, .12, .16) + mix(duo(false), duo(true), smoothstep(250., 500., x)) * .60 + FLAME * warmth(q) * .5) * (.55 + .5 * boom(1.2) + .5 * kick()), fog * .62); }
    var heat = textureSampleLevel(fire, linear, q / PIC, 0.);
    if (heat.x > .01) { // tongues with gaps
        let t = frame.time; let a = noise(vec2f(q.x / 11., q.y / 26. + t * 9.)) * .6 + noise(vec2f(q.x / 5., q.y / 12. + t * 14.)) * .4;
        heat.x *= smoothstep(.08, .62, a + min(heat.x, 1.6) * .16) * 1.25;
    }
    c = c * exp(-heat.x * .6) + glowing(heat.rg) + (duo(false) + .10) * heat.b + (duo(true) + .10) * heat.a;
    c *= master();
    if (master() < .9) { c += pic(lit, q) * (what.g + .4 * what.b) * (1. - master()) * .75; } // palms stand black in front of the last light
    c += vec3f(.75, .85, 1.) * .05 * boom(5.);
    let gray = dot(c, vec3f(.3, .5, .2));
    c = max(mix(vec3f(gray), c, 1.22), vec3f(0.)) * (1.02 - .30 * boom(.9) - .12 * kick() * go());
    return vec4f(c, 1.);
}
