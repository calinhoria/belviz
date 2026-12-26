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


// The main stage of the festival in the stadium of Cluj, before the gates open. The place is three pictures: warm
// lamps on, all lamps off, and only white lamps on stage and stands, which get their colors here. Flames and sparks are
// a simulation; moon, screens, beams, lasers and what the floor mirrors are computed.
struct Bit { move_: vec4f, life: vec4f } // place and speed; age, length of life, kind
@group(1) @binding(10) var lit: texture_2d<f32>;
@group(1) @binding(11) var dark: texture_2d<f32>;
@group(1) @binding(12) var accent: texture_2d<f32>;
@group(1) @binding(13) var parts: texture_2d<f32>; // floor, sky, screens
@group(1) @binding(14) var stage: texture_2d<f32>; // wolf, trunks and trees, stadium
@group(1) @binding(20) var<storage, read_write> bits: array<Bit>;
@group(1) @binding(21) var<storage, read> bits_read: array<Bit>;
@group(1) @binding(22) var fire: texture_2d<f32>;  // heat, sparks
const PIC = vec2f(1672., 941.);
const MOON = vec2f(837., 190.);
const FOOT = 573.; // where the stage meets the floor
const BLUE = vec3f(.0, .24, 1.);
const VIOLET = vec3f(.40, .02, 1.);
const EMBER = vec3f(1., .22, .015);
const ICE = vec3f(.16, .55, 1.);
const ROSE = vec3f(1., .02, .42);
const FOREST = vec3f(.0, .78, .34);
const FLAME = vec3f(1., .34, .055);
fn linear_of(c: vec3f) -> vec3f { return c * (c * (c * .305306 + .682171) + .012523); }
fn pic(t: texture_2d<f32>, q: vec2f) -> vec3f { return linear_of(textureSampleLevel(t, linear, q / PIC, 0.).rgb); }
// How far the new colors have come; it has its own clock, so that the next beat does not cut it short.
fn change() -> f32 { return smoothstep(0., .9, state(29u)); }


fn duo_of(k: u32, second: bool) -> vec3f { // two colors at a time, other two every sixteen beats
    var a = array<vec3f, 8>(BLUE, VIOLET, VIOLET, EMBER, FOREST, ICE, ROSE, BLUE);
    return a[(k % 4u) * 2u + select(0u, 1u, second)];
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


fn flame_x(k: u32) -> f32 { var a = array<f32, 4>(613., 1062., 384., 1294.); return a[k % 4u]; }
fn jet_x(k: u32) -> f32 { var a = array<f32, 8>(230., 461., 532., 663., 1011., 1144., 1215., 1443.); return a[k % 8u]; }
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
@compute @workgroup_size(64) fn blaze(@builtin(global_invocation_id) id: vec3u) {
    let i = id.x;
    let dt = min(frame.motion.x, .04);
    if (i >= BITS || dt <= 0.) { return; }
    seed = pcg(i ^ (bitcast<u32>(frame.time) * 31u));
    var b = bits[i];
    let n = i % 64u;
    let t = frame.time;
    if (b.life.y == 0.) { b.life = vec4f(0., .02 + rnd() * .9, 3., 0.); b.move_ = vec4f(-900., 0., 0., 0.); }
    if (n >= 52u && n < 60u) { // eight shells burst over the stadium
        let k = n - 52u; let f = f32(k);
        let d = drop() - .12 - .30 * f;
        let beat_ = beats() % 16u == k * 2u && since() < .2 && go() > .55 && (beats() / 16u) % 2u == 0u;
        if (b.life.z != 4. && ((d >= 0. && d < .25) || beat_)) { // a window, so that no slow frame can miss it
            let w = vec2f(f * 3.7, f32(beats() % 97u));
            let side = select(-1., 1., k % 2u == 0u);
            let c = vec2f(837. + side * (230. + 470. * hash(w)), 55. + 75. * hash(w + 3.));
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
    if (n >= 60u && drop() < .25 && (b.life.z != 5. || b.life.x > 1.)) { // confetti from four cannons
        let k = (i / 64u) % 4u; let side = select(-1., 1., k % 2u == 0u); let far = select(255., 640., k > 1u);
        let v = 420. + 900. * rnd(); let a = (rnd() - .5) * 1.0 - side * .14;
        b.move_ = vec4f(837. + side * far, 540., sin(a) * v, -cos(a) * v);
        b.life = vec4f(0., 3.5 + 3.5 * rnd(), 5., rnd());
    }
    b.life.x += dt;
    if (b.life.x >= b.life.y) {
        b.life.x = rnd() * dt;
        if (n < 28u) {
            let k = n / 7u; let f = shot(k);
            let r = (rnd() - .5) * 2.;
            if (f > .06) {
                b.move_ = vec4f(flame_x(k) + r * 3.5, 546., r * 34., -(110. + 900. * f * (.35 + .65 * rnd())));
                b.life.y = (.16 + .42 * rnd()) * (.5 + .7 * f) * (1.15 - .4 * abs(r)); b.life.z = 0.; b.life.w = f;
            } else { b.move_.x = -900.; b.life.y = .02 + .04 * rnd(); b.life.z = 3.; }
        } else if (n < 52u) {
            let k = (n - 28u) / 3u; let f = jet(k);
            if (f > .05) {
                let a = (rnd() + rnd() - 1.) * .17; let v = (190. + 520. * sqrt(rnd())) * f;
                b.move_ = vec4f(jet_x(k) + (rnd() - .5) * 3., 545., sin(a) * v, -cos(a) * v);
                b.life.y = .18 + .50 * rnd(); b.life.z = 1.; b.life.w = .5 + rnd();
            } else { b.move_.x = -900.; b.life.y = .03 + .05 * rnd(); b.life.z = 3.; }
        } else { // embers that drift over the floor
            b.move_ = vec4f(rnd() * PIC.x, 380. + 560. * rnd(), 0., 0.);
            b.life.y = 3. + 5. * rnd(); b.life.z = select(3., 2., rnd() < .10); b.life.w = rnd();
        }
    } else if (b.life.z != 3.) {
        var v = b.move_.zw;
        let p = b.move_.xy;
        if (b.life.z == 0.) {
            let old = b.life.x / b.life.y; let k = n / 7u;
            let at = p / 21. + vec2f(f32(k) * 7., t * 6.); let fine = p / 8. + vec2f(3., t * 9.);
            let roll = vec2f(noise(at) - .5, noise(at + 31.) - .5) * 2. + 1.2 * vec2f(noise(fine) - .5, noise(fine + 17.) - .5);
            v += (vec2f(roll.x * 5200. * (.10 + old) + (flame_x(k) - p.x) * 22. * old, -(240. + 900. * b.life.w) + roll.y * 900.) - v * 3.1) * dt;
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
        wide = mix(2.4, 6.0, old) * (.75 + .3 * b.life.w); long = wide * (1.6 + 1.2 * old);
        out.heat = vec4f(.030 * pow(1. - old, .8) * smoothstep(0., .12, old), 0., 0., 0.);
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
    for (var k = 0u; k < 4u; k++) { let f = shot(k); let o = (q - vec2f(flame_x(k), 535. - 70. * f)) / 85.; sum += f * .95 / (1. + dot(o, o)); }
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
    let o = (q - vec2f(837., 455.)) * vec2f(1., 1.1);
    let r = length(o); let l = look(); let hit_ = .30 + 1.5 * kick() + 1.2 * boom(1.5);
    if (l == 1u) { // rings fly out of the desk
        let w = fract(r * .017 - trip() * .85); let a = atan2(o.y, o.x) * 8. / TAU;
        return mix(duo(false), duo(true), step(.5, fract(r * .0085 - trip() * .425))) * smoothstep(.62, .70, w) * smoothstep(1., .94, w) * (.4 + 1.3 * step(.5, fract(a + trip() * .25))) * hit_;
    }
    if (l == 2u) { // bars jump four times a beat
        let n = floor((q.x - 837.) / 21.); let h = hash(vec2f(n, f32(tick(4u) % 512u)));
        return mix(duo(h > .8), vec3f(1.), .15 * step(.93, h)) * step(.52, h) * exp(-after(4u) * 1.6) * smoothstep(.0, .12, fract((q.x - 837.) / 21.)) * (.35 + 1.3 * go());
    }
    if (l == 3u) { // the spectrum, as high as the arch
        let x = abs(q.x - 837.); let n = floor(x / 15.); let foot = select(545., 510., mid);
        let y = (foot - q.y) / select(300., 105., mid); let v = level(clamp(n * 15. / 330., 0., 1.) * .9 + .02);
        return mix(duo(false), duo(true), clamp(y, 0., 1.)) * smoothstep(.02, -.02, y - v * v * 1.05) * step(.2, fract(x / 15.)) * step(.22, fract((foot - q.y) / 9.)) * (.5 + 1.1 * go() + .8 * kick());
    }
    return aurora(q, select(545., 512., mid), select(290., 120., mid)) * (.25 + 1.5 * kick() + 1.2 * boom(1.2)) * 1.5;
}
fn screens(q: vec2f) -> vec3f {
    if (q.y > 510. && abs(q.x - 837.) < 116.) { // front of the desk: the spectrum from the middle out
        let x = abs(q.x - 837.) / 116.; let n = floor(x * 18.);
        let bar = step(.16, fract(x * 18.)) * step(.22, fract((551. - q.y) / 4.6));
        let h = level((n + .5) / 18. * .95) * 41.;
        return mix(duo(false), duo(true), x) * bar * smoothstep(2., -2., 551. - q.y - h) * (.5 + 1.6 * go() + 1.2 * kick());
    }
    let mid = abs(q.x - 837.) < 135.;
    return graphics(q, mid) * select(.75, 1.15, mid);
}
// Light runs through the roots: out from the desk on the beat, or up with the notes.
fn sap(k: u32, q: vec2f) -> f32 {
    let o = q - vec2f(837., 520.);
    let r = length(o * vec2f(1., 1.15)) / 480.;
    let s = since(); let b = beats();
    let shock = 2.2 * exp(-pow((r - drop() * 1.1) / .16, 2.)) * smoothstep(1.6, .8, drop());
    if (k == 0u) { return 1.9 * exp(-pow((r - s * 3.0) / .20, 2.)) * smoothstep(0., .03, s) * exp(-s * 1.4) + shock; }
    if (k == 1u) { let mine = (q.x > 837.) == (b % 2u == 0u); return select(.03, 1.6 * exp(-s * 4.0), mine) + shock; }
    if (k == 2u) { let n = floor(abs(q.x - 837.) / 78.); let h = (u32(n) + 8u * 64u - tick(4u) % 8u) % 4u; return select(.03, 1.7 * exp(-after(4u) * 1.3), h == 0u) + shock; }
    let v = level(clamp(r, 0., 1.) * .9); return 1.7 * v * v + shock;
}
fn eyes(q: vec2f) -> f32 {
    let a = (q - vec2f(801., 293.)) * vec2f(1., 1.5); let b = (q - vec2f(872., 293.)) * vec2f(1., 1.5);
    return exp(-dot(a, a) / 230.) + exp(-dot(b, b) / 230.);
}
fn moon_disc(q: vec2f) -> f32 {
    let a = smoothstep(96.5, 93.5, length(q - MOON));
    let b = smoothstep(37., 35., length(q - vec2f(491., 326.))) + smoothstep(37., 35., length(q - vec2f(1183., 326.)));
    return max(a, b);
}
fn show(q: vec2f) -> vec3f {
    let on = pic(lit, q);
    let off = pic(dark, q);
    let white = pic(accent, q);
    let more = max(on - off * .4, vec3f(0.));
    let who = textureSampleLevel(stage, linear, q / PIC, 0.).rgb;
    let what = textureSampleLevel(parts, linear, q / PIC, 0.).rgb;
    let t = frame.time;
    let x = abs(q.x - 837.);
    let k = beats() / 16u;
    let heat = warmth(q);
    let tone = dot(white, vec3f(.3, .55, .15));
    let gray = vec3f(tone * smoothstep(-.02, .22, tone));
    let near = q.y > 330. && x > 470.; // the decks in front
    let deck = clamp(1. - who.r - who.g - who.b - what.r - what.g, 0., 1.) * select(0., 1., near);
    // Lamps in the picture burn calmly, each a little on its own.
    let own = noise(vec2f(t * 4., floor(q.x / 60.) * 7. + floor(q.y / 90.) * 13.)) - .5;
    var c = more * mix(.10 + .9 * level(x / 700.) * level(x / 700.), .52 + .30 * now() + .14 * pulse() + .3 * own, deck);
    c *= 1. - .75 * who.b;
    c += off * mix(1., .35, max(who.b, who.g)) * (vec3f(.07, .09, .17) + FLAME * heat * 1.9 + mix(duo(false), duo(true), smoothstep(300., 800., x)) * (.05 + .16 * now() + 1.2 * kick() + 1.4 * boom(1.6)) * select(.6, 1.6, near));
    // Trunks and firs.
    let play = (sap(look(), q) * (.22 + 1.0 * go()) + .05 + .10 * now()) * 1.25;
    let far = smoothstep(150., 560., x);
    let wood = mix(duo(false), duo(true), smoothstep(.35, .65, far + .35 * sin(q.y * .011 + trip() * .35)));
    c += (gray * wood * 1.7 + white * wood * .6 + white * .03) * play * who.g * 1.15;
    c += white * FLAME * heat * who.g * 2.4;
    // The wolf: light from below in one color, a cold edge from the moon.
    let below = smoothstep(200., 420., q.y);
    c += who.r * gray * (mix(duo(true), duo(false), below) * (.16 + .25 * now()) + (duo(false) * smoothstep(60., -90., (q.x - 837.) * select(-1., 1., beats() % 2u == 0u)) + duo(true) * .5) * 2.3 * kick()
        + vec3f(.9, .95, 1.) * .7 * boom(2.5) + vec3f(.55, .7, 1.) * (.12 + .35 * bass()) * (1. - below)) * .95;
    c += who.r * gray * (.10 + FLAME * heat * 1.6);
    let e = eyes(q) * who.r;
    c = mix(c, on * vec3f(1.5, 1.0, .7) * (.55 + 2.2 * bass() * bass() + 2.6 * kick() + 3. * boom(.8)), clamp(e * 1.3, 0., 1.) * smoothstep(.06, .30, on.r - on.b));
    c += EMBER * e * (.03 + .16 * bass() + .35 * kick() + .8 * boom(.8));
    // Stands and roof: colors sweep round the bowl, a chase runs along the ring.
    let round_ = (x - 460.) / 380.;
    let side = select(-1., 1., q.x > 837.);
    let sweep = pow(.5 + .5 * cos(round_ * 3.6 + side * .9 - trip() * 1.5), 5.);
    c += who.b * gray * (mix(duo(true), duo(false), sweep) * (.04 + 1.5 * sweep) * (.15 + 1.0 * go()) + duo(q.x > 837.) * 1.1 * kick() * go() + duo(false) * 1.6 * boom(1.3)) * .72;
    c += who.b * more * .10;
    // Small lights on the empty seats, run by the notes.
    if (who.b > .5) {
        let g = q / vec2f(7., 5.5); let id = floor(g); let h = hash(id);
        let lum = gray.r; let o = (fract(g) - .5 - .5 * (vec2f(h, hash(id + 5.)) - .5)) * vec2f(7., 5.5);
        let seat = smoothstep(.16, .03, lum) * step(.62, h) * smoothstep(130., 210., q.y);
        let w = .5 + .5 * sin(id.x * .16 * side - trip() * 3.2 + id.y * .12);
        c += seat * exp(-dot(o, o) * 1.1) * mix(vec3f(.8, .9, 1.), duo(h > .8), .75) * (.05 + 2.4 * w * w * w * (.15 + go()) + 2.2 * go() * step(.90, hash(id + f32(tick(4u) % 64u))) * exp(-after(4u) * 2.) + 2. * boom(1.));
    }
    // Moons: discs of light that beat with the bass.
    let disc = moon_disc(q) * clamp(1. - who.r - who.g, 0., 1.);
    c = mix(c, on * mix(vec3f(1.), duo(false) * 1.6 + .25, .30) * (.16 + .62 * bass() + .75 * kick() + 1.3 * boom(1.2)), disc * smoothstep(.05, .2, on.b));
    // Screens between and behind the trunks.
    if (what.b > .01) { c = mix(c, screens(q) + off * .06, what.b); }
    // Sky and hills.
    if (what.g > .01) {
        let r = length(q - MOON);
        var s = on * 1.15;
        s += vec3f(.45, .65, 1.) * (exp(-max(r - 95., 0.) / 34.) * .16 + exp(-max(r - 95., 0.) / 150.) * .06) * (.25 + 1.1 * bass() + .25 * pulse()) * (1. - disc);
        let id = floor(q / 15.); let h = hash(id); let p = (id + .2 + .6 * vec2f(hash(id + 4.), hash(id + 9.))) * 15.;
        s += vec3f(.8, .87, 1.) * step(.90, h) * exp(-dot(q - p, q - p) * 1.6) * (.20 + .16 * sin(t * (1. + 2. * h) + h * 90.)) * smoothstep(110., 60., q.y);
        c = mix(c, s, what.g * (1. - disc));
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
fn beams(q: vec2f, solid: f32) -> vec3f {
    var from_ = array<vec2f, 4>(vec2f(736., 148.), vec2f(686., 162.), vec2f(600., 222.), vec2f(536., 222.));
    let l = look(); let g = go();
    let white = vec3f(1.) * (.18 * boom(2.5) + .02 * kick());
    let ca = duo(false) + white; let cb = duo(true) + white;
    let x = q.x - 837.; let side = select(-1., 1., x > 0.);
    var c = vec3f(0.);
    // Over the stage, into the sky.
    if (q.y < 235.) {
        for (var i = 0u; i < 8u; i++) {
            let sd = select(1., -1., i < 4u); let f = from_[i % 4u];
            let o = q - vec2f(837. + sd * (837. - f.x), f.y);
            let slow = sd * (.15 + .14 * f32(i % 4u)) + .2 * sin(trip() * .3 + f32(i));
            let v = ray(o, mix(slow, aiming(f32(i % 4u), sd), g), 5., .062) * lamp(i, l);
            c += select(ca, cb, i % 2u == 1u) * (v + exp(-dot(o, o) / 40.) * lamp(i, l) * 1.6) * (1. - solid * .75);
        }
    }
    // From the edge of the stage, in front of everything.
    if (g > .02 && q.y < 552.) {
        for (var i = 0u; i < 12u; i++) {
            let k = f32(i) - 5.5; let o = vec2f(x - k * 96., q.y - 549.);
            let sd = select(-1., 1., k > 0.);
            let v = lamp(i + 3u, (l + 1u) % 4u) * g;
            let a = aiming(abs(k) - .5, sd) * .8;
            c += select(cb, ca, i % 2u == 1u) * (ray(o, a, 3.4, .036) * .62 + exp(-dot(o, o) / 30.) * 1.6) * v;
        }
    }
    // From the ring of the roof down into the arena.
    if (g > .02 && q.y > 90. && q.y < 700.) {
        for (var i = 0u; i < 5u; i++) {
            let k = f32(i); let hang = vec2f(790. - k * 88., 98. + 134. * pow(k / 4., .8));
            let o = vec2f(x * side - hang.x, q.y - hang.y);
            let a = -PI + .55 + .10 * k + .42 * sin(trip() * .9 + k * .7 + side * .8) * select(1., -1., l % 2u == 0u);
            let v = lamp(i + select(0u, 2u, side > 0.), (l + 2u) % 4u) * g;
            c += select(ca, cb, (i % 2u == 1u) == (side > 0.)) * (ray(o, a, 4., .045) * .75 + exp(-dot(o, o) / 30.) * 1.4) * v * smoothstep(700., 540., q.y);
        }
    }
    return c * (.30 + 1.1 * fbm(q * vec2f(.006, .008) + vec2f(frame.time * .12, frame.time * .08)));
}
// The wolf looks: two red rays out of its eyes over the floor.
fn stare(q: vec2f) -> vec3f {
    let v = max(boom(.35) * 1.6, go() * f32(look() % 2u == 0u) * (.35 + 1.1 * kick()));
    if (v < .02 || q.y < 285.) { return vec3f(0.); }
    var c = vec3f(0.);
    for (var i = 0; i < 2; i++) {
        let sd = select(1., -1., i == 0);
        let o = q - vec2f(837. + sd * 35.5, 293.);
        for (var j = 0; j < 3; j++) {
            let a = PI - sd * (.12 + .30 * f32(j) + .55 * sin(trip() * .8 + f32(j) * .5)) ;
            let d = vec2f(sin(a), -cos(a)); let far = dot(o, d);
            if (far < 3.) { continue; }
            let g = abs(o.x * d.y - o.y * d.x);
            c += (vec3f(1., .05, .01) * (exp(-g * g / (2. + far * .012)) + .16 * exp(-g / 9.)) + vec3f(1., .5, .2) * exp(-g * g * 1.4)) * (.55 + .7 * noise(vec2f(far * .05 - frame.time * 9., f32(j * 2 + i) * 7.))) * smoothstep(3., 30., far) * select(.55, 1., j == 0);
        }
    }
    return c * v * .8;
}
// Cold smoke shot straight up: at the drop, and at the start of every sixteen beats.
fn cryo_time() -> f32 { return min(drop(), select(9., since() + state(30u) * f32(beats() % 16u), go() > .5)); }
fn cryo(q: vec2f) -> f32 {
    let s = cryo_time();
    if (s > 2.4 || q.y > 552.) { return 0.; }
    let x = abs(q.x - 837.);
    var d = 0.;
    for (var i = 0; i < 3; i++) {
        var at = array<f32, 3>(172., 338., 545.);
        let up = 549. - q.y;
        let top = 390. * (1. - exp(-s * 4.2));
        let wide = 7. + up * .15 + 16. * s;
        let o = (x - at[i] - (noise(vec2f(up * .02 - s * 7., f32(i) * 5.)) - .5) * up * .16) / wide;
        let puff = fbm(vec2f(x * .035 + f32(i) * 9., up * .028 - s * 11.));
        d += exp(-o * o * 1.6) * smoothstep(.22, .62, puff + .22 * exp(-o * o)) * smoothstep(top, top * .55, up) * smoothstep(up * .0035 + .95, up * .0015 + .25, s - up * .0016);
    }
    return clamp(d, 0., 1.) * smoothstep(0., .04, s);
}
fn lasers(q: vec2f) -> vec3f { // two fans of thin lines from the outer trunks over the stands
    let p = (beats() / 16u) % 4u;
    let v = go() * (.35 + 1.0 * kick() + 1.2 * boom(.8)) * f32(p < 9u);
    if (v < .01) { return vec3f(0.); }
    var c = vec3f(0.);
    for (var i = 0; i < 2; i++) {
        let side = select(1., -1., i == 0);
        let o = (q - vec2f(837. + side * 463., 468.)) * vec2f(side, -1.);
        let r = length(o);
        if (o.x < 2.) { continue; }
        let mid = .30 + .34 * sin(trip() * 1.4 + f32(i) * PI);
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
fn dance_floor(q: vec2f) -> vec3f {
    let off = pic(dark, q);
    let on = pic(lit, q);
    let deep = q.y - FOOT;
    let x = q.x - 837.;
    let torn = noise(vec2f(q.x * .035, q.y * .22 / (1. + deep * .008))) - .5;
    let fine = noise(vec2f(q.x * .15, q.y * .45)) - .5;
    let gloss = (.45 + 9. * dot(off, vec3f(.33))) * .85 * (.55 + .9 * noise(vec2f(q.x * .05, q.y * .12)));
    var c = off * vec3f(.035, .045, .08) + max(on - off * .5, vec3f(0.)) * (.10 + .15 * now());
    c += off * FLAME * warmth(q) * 1.6;
    // Rings of light run to the viewer on the beat.
    let z = 300. / max(q.y - 440., 60.);
    let p = vec2f(x / 420. * z, (z - 2.2) * 1.1);
    let r = length(p); let s = since();
    let ring = exp(-pow((r - s * 3.6) / .20, 2.)) * exp(-s * 1.6) * smoothstep(0., .07, s);
    c += off * mix(duo(false), duo(true), .5 + .5 * sin(r * 3. - trip() * .5)) * (ring * 9. + 7. * exp(-pow((r - drop() * 1.6) / .3, 2.)) * boom(.9) + .4 * level(clamp(r * .4, 0., 1.))) * (.3 + .75 * now());
    // The stage in the polished floor: long soft streaks.
    var m = vec3f(0.);
    let look = vec2f(q.x + (torn * 16. + fine * 7.) * (.4 + deep * .006), FOOT - 6. - deep * 1.02 + fine * (12. + deep * .10) + torn * 20.);
    for (var i = -2; i <= 2; i++) { m += mirror(vec2f(look.x, min(look.y + f32(i) * (10. + deep * .09), FOOT - 8.))) * (3. - abs(f32(i))); }
    c += m / 9. * gloss * mix(1.25, .26, smoothstep(0., 300., deep)) * smoothstep(-4., 10., deep);
    return c;
}
@fragment fn draw(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let q = at.xy / frame.size * PIC;
    let what = textureSampleLevel(parts, linear, q / PIC, 0.);
    var c = vec3f(0.);
    if (what.r < .99) { c = show(q); }
    if (what.r > .01) { c = mix(c, dance_floor(q), what.r); }
    let who = textureSampleLevel(stage, linear, q / PIC, 0.).rgb;
    // Coloured smoke at the foot of the stage.
    let m = fbm(vec2f(q.x * .006 + frame.time * .05, q.y * .013 - frame.time * .04));
    let x = abs(q.x - 837.);
    c += mix(duo(false), duo(true), smoothstep(100., 600., x)) * smoothstep(.35, .85, m) * exp(-pow((q.y - 520.) / 62., 2.)) * smoothstep(690., 560., x) * (.02 + .06 * now() + .30 * kick() + .6 * boom(1.)) * (1. - what.r);
    c += beams(q, max(who.r, max(who.g, who.b)));
    if (q.y < 640. && q.y > 200. && x > 463.) { c += lasers(q) * (1. - .8 * what.r); }
    let fog = cryo(q);
    if (fog > .003) { c = mix(c, (vec3f(.30, .34, .40) + mix(duo(false), duo(true), smoothstep(250., 500., x)) * .55 + FLAME * warmth(q) * .5) * (.55 + .5 * boom(1.2) + .5 * kick()), fog * .85); }
    let heat = textureSampleLevel(fire, linear, q / PIC, 0.);
    c = c * exp(-heat.x * .6) + glowing(heat.rg) + (duo(false) + .10) * heat.b + (duo(true) + .10) * heat.a;
    c *= master();
    c += stare(q);
    c += vec3f(.75, .85, 1.) * .05 * boom(5.);
    return vec4f(c * 1.1, 1.);
}
