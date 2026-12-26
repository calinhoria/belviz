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


// A fairy-tale main stage by a lake, before the gates open. The place is three pictures: lamps on, all lamps off, and
// only white lamps on the building, which get their colors here. Flames, sparks, shells, paper and the dust of the book
// are a simulation; fountains, screen, beams, lasers and what lake and floor mirror are computed.
struct Bit { move_: vec4f, life: vec4f } // place and speed; age, length of life, kind
@group(1) @binding(10) var lit: texture_2d<f32>;
@group(1) @binding(11) var dark: texture_2d<f32>;
@group(1) @binding(12) var accent: texture_2d<f32>;
@group(1) @binding(13) var parts: texture_2d<f32>; // floor, sky, lake
@group(1) @binding(14) var stage: texture_2d<f32>; // glass, building, pages of the book
@group(1) @binding(20) var<storage, read_write> bits: array<Bit>;
@group(1) @binding(21) var<storage, read> bits_read: array<Bit>;
@group(1) @binding(22) var fire: texture_2d<f32>;  // heat, sparks, two colors of paper and shells
@group(1) @binding(23) var ids: texture_2d<f32>;   // number of the piece of glass, waterfalls
@group(1) @binding(24) var gear: texture_2d<f32>;
const PIC = vec2f(1672., 941.);
const WATER = 590.; // where the stage meets the lake
const FOOT = 690.;  // where the fence meets the floor
const VIOLET = vec3f(.40, .02, 1.);
const AQUA = vec3f(.0, .62, .80);
const GOLD = vec3f(1., .42, .04);
const ROSE = vec3f(1., .02, .42);
const BLUE = vec3f(.0, .20, 1.);
const MINT = vec3f(.0, .85, .35);
const FLAME = vec3f(1., .34, .055);
fn linear_of(c: vec3f) -> vec3f { return c * (c * (c * .305306 + .682171) + .012523); }
fn pic(t: texture_2d<f32>, q: vec2f) -> vec3f { return linear_of(textureSampleLevel(t, linear, q / PIC, 0.).rgb); }
// How far the new colors have come; it has its own clock, so that the next beat does not cut it short.
fn change() -> f32 { return smoothstep(0., .9, state(29u)); }


fn duo_of(k: u32, second: bool) -> vec3f { // two colors at a time, other two every sixteen beats
    let p = k % 4u;
    if (second) { return select(select(select(VIOLET, ROSE, p == 2u), GOLD, p == 1u), AQUA, p == 0u); }
    return select(select(select(MINT, BLUE, p == 2u), ROSE, p == 1u), VIOLET, p == 0u);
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


fn flame_x(k: u32) -> f32 { let i = k % 6u; return select(select(select(select(select(1410., 262., i == 4u), 997., i == 3u), 676., i == 2u), 1052., i == 1u), 617., i == 0u); }
fn flame_y(k: u32) -> f32 { return select(516., 552., k > 3u); }
fn jet_x(k: u32) -> f32 { let i = k % 8u; return select(select(select(select(select(select(select(1460., 1328., i == 6u), 1108., i == 5u), 952., i == 4u), 722., i == 3u), 566., i == 2u), 346., i == 1u), 214., i == 0u); }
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
    if (n >= 54u && n < 60u) { // six shells burst over the stadium
        let k = n - 54u; let f = f32(k);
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
        let k = (i / 64u) % 4u; let side = select(-1., 1., k % 2u == 0u); let far = select(300., 640., k > 1u);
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
        } else { // golden dust that rises out of the book
            let a = (rnd() - .5) * 1.5; let v = 60. + 260. * rnd() * (.3 + now()) + 380. * boom(1.) * rnd();
            b.move_ = vec4f(837. + (rnd() - .5) * 300., 262. + 30. * rnd(), sin(a) * v, -cos(a) * v);
            b.life.y = 1.5 + 3.5 * rnd(); b.life.z = select(3., 2., rnd() < .10 + .35 * now()); b.life.w = rnd();
        }
    } else if (b.life.z != 3.) {
        var v = b.move_.zw;
        let p = b.move_.xy;
        if (b.life.z == 0.) {
            let old = b.life.x / b.life.y; let k = n / 5u;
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
// The screen in the arch, behind the lotus.
fn arch(q: vec2f) -> f32 { let o = (q - vec2f(837., 552.)) / vec2f(136., 143.); return smoothstep(1.0, .97, length(o)) * step(q.y, 552.); }
// How the building is lit: a ring from the book on the beat, the two halves in turn, a run of columns, or the notes.
fn wash(k: u32, q: vec2f) -> f32 {
    let r = length((q - vec2f(837., 330.)) * vec2f(1., 1.2)) / 560.;
    let s = since(); let b = beats();
    let shock = 2.0 * exp(-pow((r - drop() * 1.1) / .16, 2.)) * smoothstep(1.6, .8, drop());
    if (k == 0u) { return 1.7 * exp(-pow((r - s * 2.8) / .22, 2.)) * smoothstep(0., .03, s) * exp(-s * 1.2) + shock; }
    if (k == 1u) { let mine = (q.x > 837.) == (b % 2u == 0u); return select(.03, 1.4 * exp(-s * 4.0), mine) + shock; }
    if (k == 2u) { let n = floor(abs(q.x - 837.) / 82.); let h = (u32(n) + 8u * 64u - tick(4u) % 8u) % 4u; return select(.03, 1.6 * exp(-after(4u) * 1.3), h == 0u) + shock; }
    // The notes climb the walls.
    let x = abs(q.x - 837.) / 700.; let up = (570. - q.y) / 420.; let v = level(clamp(x, 0., 1.) * .9);
    return 1.5 * smoothstep(.08, -.10, up - v * 1.05) * (.4 + .9 * kick()) + shock;
}
// Every piece of glass has a number, and flashes on its own.
fn glass(q: vec2f, on: vec3f, off: vec3f) -> vec3f {
    let n = u32(textureLoad(ids, vec2i(clamp(q, vec2f(0.), PIC - 1.)), 0).r * 255. + .5);
    let f = f32(n); let l = look(); let x = abs(q.x - 837.);
    var v = 0.;
    let o = q - vec2f(837., 182.);
    let rose = length(o) < 54.;
    var h = hash(vec2f(f, 3.));
    if (rose) { h = fract(floor((atan2(o.y, o.x) / TAU + .5) * 12.) / 12.); }
    if (l == 0u) { v = .25 + 1.7 * kick(); }
    else if (l == 1u) { v = .12 + 1.6 * exp(-after(2u) * 1.4) * select(0., 1., u32(h * 12.) % 2u == tick(2u) % 2u); }
    else if (l == 2u) { v = .08 + 1.8 * exp(-after(4u) * .9) * select(step(.62, hash(vec2f(f, f32(tick(4u) % 512u)))), smoothstep(.3, .0, abs(fract(h - f32(tick(4u) % 12u) / 12. + .5) - .5)), rose); }
    else { let e = level(select(h, x / 110., q.y > 400. && x < 110.) * .85); v = .10 + 1.9 * e * e; }
    v = mix(.35 + .5 * level(h * .8), v, go()) + 1.5 * boom(1.1);
    let lum = dot(on, vec3f(.35, .4, .25));
    let tint = mix(duo(false), duo(true), step(.5, fract(h * 7.3)));
    return mix(on, tint * lum * 2.4 + lum * .12, .45 + .4 * go()) * v + off * .1;
}
// The book: golden light in the pages, and lines that are written with the notes.
fn book(q: vec2f, on: vec3f) -> vec3f {
    let x = abs(q.x - 837.); let side = select(0., 1., q.x > 837.);
    let bow = 14. * sin(clamp(x / 95., 0., 1.6) * PI * .62);
    let y = q.y + bow - 276.;
    let row = floor(y / 9.); let in_ = window(vec2f(x, y), vec2f(18., 0.), vec2f(134., 54.), 3.);
    let at = mix(134. - x, x - 0., side) / 134.; // from left to right on both pages
    let turn_ = trip() * .55; let line_ = row + side * 6.;
    let done = clamp((fract(turn_ / 12.) * 12. - line_), 0., 1.);
    let pen = exp(-pow((at - done) * 134. / 7., 2.)) * step(.001, done) * step(done, .999);
    let word = noise(vec2f(at * 34. + line_ * 17., 3.)); let wave_ = (word - .5) * 4.5 * smoothstep(.1, .5, level(at * .8));
    let stroke = exp(-pow((fract(y / 9.) - .5) * 9. + wave_, 2.) / .9) * step(at, done) * smoothstep(.22, .40, noise(vec2f(at * 9. + line_ * 5., 8.)));
    var c = on * vec3f(1.1, .80, .50) * (.10 + .22 * now() + .55 * kick() + 1.1 * boom(1.2));
    c += on * mix(duo(false), duo(true), side) * .5 * kick();
    c += in_ * (vec3f(1., .45, .08) * stroke * (.5 + 1.2 * now()) + vec3f(1., .8, .4) * pen * exp(-pow((fract(y / 9.) - .5) * 3., 2.)) * 3.);
    // Light wells up from the fold.
    c += on * vec3f(1., .65, .25) * exp(-x / 26.) * (.3 + 1.6 * bass() * go() + 2. * boom(1.));
    return c;
}
fn window(q: vec2f, a: vec2f, b: vec2f, soft_: f32) -> f32 { let d = min(q - a, b - q); return smoothstep(0., soft_, d.x) * smoothstep(0., soft_, d.y); }
fn falls(q: vec2f, on: vec3f, white: vec3f) -> vec3f {
    let t = frame.time; let x = abs(q.x - 837.);
    let fallen = q.y - 366.; let speed = sqrt(max(fallen, 0.) + 12.);
    // Strands stretch as they fall.
    let a = noise(vec2f(q.x * .42, speed * 1.9 - t * 7.5)); let b = noise(vec2f(q.x * .17 + 9., speed * 1.1 - t * 6.)); let f = noise(vec2f(q.x * .9, speed * 4. - t * 15.));
    let v = .25 + 1.5 * smoothstep(.25, .8, a * .5 + b * .35 + f * .25);
    let run = pow(.5 + .5 * cos((speed * .11 - trip() * .8) * TAU), 4.);
    let c = mix(duo(q.x < 837.), vec3f(.35, .75, 1.), .18);
    let lum = dot(white, vec3f(.33)) * .8 + dot(on, vec3f(.33)) * .7;
    return lum * v * (c * (.25 + .8 * go() * run + 1.5 * kick() + 1.8 * boom(1.)) * 1.7 + vec3f(.5, .7, .9) * .10);
}
struct Gear { color: vec3f, cover: f32 }
fn gears(q: vec2f) -> Gear { // clockwork: a tooth on every half beat
    var at = array<vec4f, 5>(vec4f(387.5, 416., 54., 1.), vec4f(338., 461., 43., -1.27), vec4f(1288., 410., 53.5, -1.), vec4f(1322., 432., 26., 2.05), vec4f(1315., 464., 21., -2.6));
    var g: Gear; g.color = vec3f(0.); g.cover = 0.;
    if (abs(abs(q.x - 837.) - 470.) > 90. || abs(q.y - 425.) > 75.) { return g; }
    let step_ = f32(tick(2u) % 720u) - 1. + 1. - pow(1. - min(after(2u) * 2.6, 1.), 3.);
    let a = (step_ * TAU / 24.) * mix(.25, 1., go()) + trip() * .05;
    for (var i = 0; i < 5; i++) {
        let k = at[i]; let o = q - k.xy; let r = length(o);
        if (r > k.z + 1. || (i == 1 && (q.y > 485. || length(q - vec2f(349., 498.)) < 19.))) { continue; }
        let p = turn(o, -a * k.w) / k.z * .965;
        let cover = smoothstep(k.z + .5, k.z - 1., r);
        let c = linear_of(textureSampleLevel(gear, linear, p * .5 + .5, 0.).rgb);
        g.color = mix(g.color, c, cover); g.cover = max(g.cover, cover);
    }
    return g;
}
// The butterflies beat their wings.
fn flutter(q: vec2f) -> vec2f {
    if (q.y < 140. || q.y > 322.) { return q; }
    let side = select(-1., 1., q.x > 837.);
    let d = (q.x - 837.) * side - 205.; // from the body outwards
    if (d < 0. || d > 160.) { return q; }
    let beat_ = (.5 + .5 * sin(trip() * 1.6)) * .10 + .30 * kick() * (.4 + .6 * go()) + .15 * boom(1.) * (.5 + .5 * sin(drop() * 26.));
    let s = 1. - beat_ * smoothstep(140., 156., q.y) * smoothstep(322., 306., q.y);
    let wide = 116.;
    var from_ = d / s;
    if (d > wide * s) { from_ = mix(wide, 160., (d - wide * s) / (160. - wide * s)); }
    return vec2f(837. + side * (205. + from_), q.y + (from_ - d) * .10);
}
// A row of fountains on the lake: the notes, low in the middle.
fn fountains(q: vec2f) -> vec3f {
    let x = q.x - 837.; let up = WATER + 9. - q.y;
    if (abs(x) > 512. || up < 0. || up > 330.) { return vec3f(0.); }
    let t = frame.time; let gap = 24.; let n = round(x / gap);
    var c = vec3f(0.);
    for (var j = -1; j <= 1; j++) {
        let k = n + f32(j); let a = abs(k) / 21.;
        if (a > 1.) { continue; }
        let e = level(a * .9);
        var high = 12. + 125. * e * e * (.35 + .65 * go()) + 205. * smoothstep(0., .25, drop()) * exp(-drop() * .75) * (.6 + .4 * cos(k * .6));
        if (look() == 2u) { high = mix(high, 14. + 120. * exp(-after(2u) * 1.5) * f32((u32(k + 64.) + tick(2u)) % 3u == 0u), go() * .8); }
        let u = up / high;
        if (u > 1.15) { continue; }
        let lean = sin(trip() * .7 + k * .22) * 9. * u * u;
        let o = x - k * gap - lean;
        let wide = 1.3 + 4.5 * u * u;
        let flow = noise(vec2f(k * 7. + o * .5, up * .11 - t * 17.)); let drops = noise(vec2f(o * .8 + k * 3., up * .35 - t * 10.));
        let v = exp(-o * o / (wide * wide)) * smoothstep(1.12, .75, u + (drops - .5) * .3) * (.35 + 1.1 * flow) * mix(1., .55 + drops, u);
        let foot = exp(-up / 7.) * exp(-o * o / 50.) * .5;
        c += (mix(duo(true), duo(false), a) * 1.5 + vec3f(.20, .24, .28)) * (v + foot) * (.35 + .6 * e + .8 * kick() * go() + boom(1.));
    }
    return c;
}
fn show(q0: vec2f) -> vec3f {
    let q = flutter(q0);
    var on = pic(lit, q);
    let off = pic(dark, q);
    let white = pic(accent, q);
    let who = textureSampleLevel(stage, linear, q / PIC, 0.).rgb;
    let what = textureSampleLevel(parts, linear, q / PIC, 0.).rgb;
    let t = frame.time; let x = abs(q.x - 837.); let heat = warmth(q); let g = go();
    let more = max(on - off * .4, vec3f(0.));
    let tone = dot(white, vec3f(.3, .55, .15));
    let gray = vec3f(tone * smoothstep(-.02, .20, tone));
    let near = q.y > 610. || (x > 590. && q.y > 350.);
    let deck = clamp(1. - who.r - who.g - who.b - what.r - what.g, 0., 1.) * select(0., 1., near);
    // Lamp chains: they run along ramps and arches, four steps to a beat; lanterns in front burn calmly.
    let own = noise(vec2f(t * 4., floor(q.x / 60.) * 7. + floor(q.y / 90.) * 13.)) - .5;
    let place_ = u32(floor(x / 15.) + floor(q.y / 34.) + 64.);
    var chain = .16 + .55 * now();
    if (look() % 2u == 0u) { chain = .10 + 1.5 * exp(-after(4u) * .7) * f32((place_ + 1024u - tick(4u) % 1024u) % 4u == 0u); } else { chain = .10 + 1.5 * kick(); }
    chain = mix(.45, chain, g) + 1.4 * boom(1.1);
    var c = more * mix(chain, .55 + .28 * now() + .20 * kick() + .3 * own, deck);
    c += off * mix(1., .30, who.g) * (vec3f(.07, .08, .15) + FLAME * heat * 1.7 + mix(duo(false), duo(true), smoothstep(300., 800., x)) * (.05 + .14 * now() + 1.1 * kick() + 1.3 * boom(1.6)) * select(.5, 1.5, near));
    // Stone, towers, ornaments.
    let play_ = (wash(look(), q) * (.20 + 1.0 * g) + .06 + .10 * now()) * 1.1;
    let color = mix(duo(false), duo(true), smoothstep(.35, .65, smoothstep(120., 620., x) + .35 * sin(q.y * .012 + trip() * .5)));
    c += (gray * color * 1.7 + white * color * .5 + white * .025) * play_ * who.g;
    c += white * FLAME * heat * who.g * 1.8 + white * vec3f(.8, .88, 1.) * .5 * boom(2.5) * who.g;
    if (who.r > .01) { c = mix(c, glass(q, on, off), who.r); }
    if (who.b > .01) { c = mix(c, book(q, on) + white * FLAME * heat * .8, who.b); }
    // Screen in the arch.
    let inside = arch(q) * (1. - who.r) * smoothstep(.055, .012, dot(on, vec3f(.4, .4, .2)));
    if (inside > .01) { c = mix(c, graphics(q, true) * 1.1, inside); }
    let water = textureSampleLevel(ids, linear, q / PIC, 0.).g;
    if (water > .01) { c = mix(c, falls(q, on, white), water); }
    let wheel = gears(q);
    if (wheel.cover > 0.) { c = mix(c, wheel.color * (vec3f(.30 + .5 * chain) + color * play_ * 1.3 + FLAME * heat), wheel.cover); }
    if (what.g > .01) {
        let id = floor(q / 15.); let h = hash(id); let p = (id + .2 + .6 * vec2f(hash(id + 4.), hash(id + 9.))) * 15.;
        let s = on + vec3f(.8, .87, 1.) * step(.90, h) * exp(-dot(q - p, q - p) * 1.6) * (.24 + .16 * sin(t * (1. + 2. * h) + h * 90.));
        // A glow of the show in the haze behind the building.
        c = mix(c, s + color * exp(-length((q - vec2f(837., 210.)) * vec2f(.55, 1.)) / 95.) * (.02 + .10 * now() + .30 * kick() * g + .5 * boom(1.)), what.g);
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
fn roof(i: u32) -> vec2f {
    if (i < 3u) { return select(select(vec2f(638., 189.), vec2f(684., 165.), i == 1u), vec2f(721., 145.), i == 0u); }
    return select(select(vec2f(148., 253.), vec2f(207., 228.), i == 4u), vec2f(338., 236.), i == 3u);
}
fn beams(q: vec2f, solid: f32) -> vec3f {
    let l = look(); let g = go();
    let white = vec3f(1.) * (.18 * boom(2.5) + .02 * kick());
    let ca = duo(false) + white; let cb = duo(true) + white;
    let x = q.x - 837.; let side = select(-1., 1., x > 0.);
    var c = vec3f(0.);
    // Over the stage, into the sky.
    if (q.y < 256.) {
        for (var i = 0u; i < 12u; i++) {
            let sd = select(1., -1., i < 6u); let f = roof(i % 6u);
            let o = q - vec2f(837. + sd * (837. - f.x), f.y);
            let slow = sd * (.12 + .10 * f32(i % 6u)) + .2 * sin(trip() * .3 + f32(i));
            let v = ray(o, mix(slow, aiming(f32(i % 6u), sd), g), 5., .062) + exp(-dot(o, o) / 40.) * 1.6;
            if (v < .001) { continue; }
            c += select(ca, cb, i % 2u == 1u) * v * lamp(i, l) * (1. - solid * .75);
        }
    }
    // From the edge of the stage, in front of everything.
    if (g > .02 && q.y < 552.) {
        for (var i = 0u; i < 12u; i++) {
            let k = f32(i) - 5.5; let o = vec2f(x - k * 96., q.y - 549.);
            let sd = select(-1., 1., k > 0.);
            let v = ray(o, aiming(abs(k) - .5, sd) * .8, 3.4, .036) * .62 + exp(-dot(o, o) / 30.) * 1.6;
            if (v < .001) { continue; }
            c += select(cb, ca, i % 2u == 1u) * v * lamp(i + 3u, (l + 1u) % 4u) * g;
        }
    }
    // From the loudspeaker towers down over the lake.
    if (g > .02 && q.y > 90. && q.y < 700.) {
        for (var i = 0u; i < 5u; i++) {
            let k = f32(i); let hang = vec2f(604. + 14. * k, 186. + 3. * k);
            let o = vec2f(x * side - hang.x, q.y - hang.y);
            let a = -PI + .30 + .24 * k + .42 * sin(trip() * .9 + k * .7 + side * .8) * select(1., -1., l % 2u == 0u);
            let v = lamp(i + select(0u, 2u, side > 0.), (l + 2u) % 4u) * g;
            c += select(ca, cb, (i % 2u == 1u) == (side > 0.)) * (ray(o, a, 4., .045) * .75 + exp(-dot(o, o) / 30.) * 1.4) * v * smoothstep(700., 540., q.y);
        }
    }
    return c * (.30 + 1.1 * fbm(q * vec2f(.006, .008) + vec2f(frame.time * .12, frame.time * .08)));
}
// Light stands up out of the open book.
fn wonder(q: vec2f) -> vec3f {
    let v = max(boom(.55) * 1.5, go() * f32(look() % 2u == 0u) * (.18 + .75 * kick()));
    if (v < .02 || q.y > 300.) { return vec3f(0.); }
    var c = 0.; let o = q - vec2f(837., 296.);
    for (var i = 0; i < 7; i++) { let k = f32(i) - 3.; c += ray(o, k * (.17 + .07 * sin(trip() * .7)) + .10 * sin(trip() * .9 + k), 7., .040) * (.55 + .45 * sin(trip() * 2. + k * 2.1)); }
    c += exp(-abs(o.x) / 90.) * exp(o.y / 110.) * .35;
    return (vec3f(1., .50, .10) * 1.1 + duo(false) * .25) * c * v * smoothstep(300., 262., q.y) * (.45 + .9 * fbm(q * .012 + vec2f(0., frame.time * .5)));
}
// Cold smoke shot straight up: at the drop, and at the start of every sixteen beats.
fn cryo_time() -> f32 { return min(drop(), select(9., since() + state(30u) * f32(beats() % 16u), go() > .5 && (beats() / 16u) % 2u == 1u)); }
fn cryo(q: vec2f) -> f32 {
    let s = cryo_time();
    if (s > 2.4 || q.y > 562.) { return 0.; }
    let x = abs(q.x - 837.);
    var d = 0.;
    for (var i = 0; i < 3; i++) {
        var at = array<f32, 3>(212., 452., 600.);
        let up = 560. - q.y;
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
        let o = (q - vec2f(837. + side * 424., 186.)) * vec2f(side, -1.);
        let r = length(o);
        if (o.x < 2.) { continue; }
        let mid = -.05 + .34 * sin(trip() * 1.4 + f32(i) * PI);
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
fn ripple(q: vec2f) -> vec3f { // the lake
    let t = frame.time; let deep = q.y - WATER; let on = pic(lit, q); let off = pic(dark, q);
    let a = noise(vec2f(q.x * .045 + t * .5, q.y * .38 - t * 1.6)) - .5; let b_ = noise(vec2f(q.x * .13 - t * .8, q.y * .8 - t * 2.6)) - .5;
    let hit_ = kick() * go() + boom(1.);
    let look_ = vec2f(q.x + (a * 13. + b_ * 6.) * (1. + 1.5 * hit_), WATER - 4. - deep * 2.6 + (a * 26. + b_ * 16.));
    var m = vec3f(0.);
    for (var i = -1; i <= 1; i++) { m += mirror(vec2f(look_.x, min(look_.y + f32(i) * 15., WATER - 5.))) * (2. - abs(f32(i))); }
    var c = m * .25 * (1.15 + 1.6 * b_) + off * .10 + on * .20;
    c += mix(duo(true), duo(false), smoothstep(100., 600., abs(q.x - 837.))) * smoothstep(.12, .42, a + b_ * .8) * (.02 + .10 * now() + .22 * hit_);
    return c;
}
fn dance_floor(q: vec2f) -> vec3f {
    let off = pic(dark, q);
    let on = pic(lit, q);
    let deep = q.y - FOOT;
    let x = q.x - 837.;
    let torn = noise(vec2f(q.x * .035, q.y * .22 / (1. + deep * .008))) - .5;
    let fine = noise(vec2f(q.x * .15, q.y * .45)) - .5;
    let gloss = (.40 + 8. * dot(off, vec3f(.33))) * .60 * (.55 + .9 * noise(vec2f(q.x * .05, q.y * .12)));
    var c = off * vec3f(.035, .045, .08) + max(on - off * .5, vec3f(0.)) * (.10 + .15 * now());
    c += off * FLAME * warmth(q) * 1.6;
    // Rings of light run to the viewer on the beat.
    let z = 300. / max(q.y - 560., 60.);
    let p = vec2f(x / 420. * z, (z - 2.2) * 1.1);
    let r = length(p); let s = since();
    let ring = exp(-pow((r - s * 3.6) / .20, 2.)) * exp(-s * 1.6) * smoothstep(0., .07, s);
    c += off * mix(duo(false), duo(true), .5 + .5 * sin(r * 3. - trip() * .5)) * (ring * 9. + 7. * exp(-pow((r - drop() * 1.6) / .3, 2.)) * boom(.9) + .4 * level(clamp(r * .4, 0., 1.))) * (.3 + .75 * now());
    // The stage in the polished floor: long soft streaks.
    var m = vec3f(0.);
    let look = vec2f(q.x + (torn * 16. + fine * 7.) * (.4 + deep * .006), FOOT - 6. - deep * 1.75 + fine * (12. + deep * .10) + torn * 20.);
    for (var i = -2; i <= 2; i++) { m += mirror(vec2f(look.x, min(look.y + f32(i) * (12. + deep * .13), FOOT - 8.))) * (3. - abs(f32(i))); }
    c += m / 9. * gloss * mix(1.25, .26, smoothstep(0., 250., deep)) * smoothstep(-4., 10., deep);
    return c;
}
@fragment fn draw(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let q = at.xy / frame.size * PIC;
    let what = textureSampleLevel(parts, linear, q / PIC, 0.);
    var c = vec3f(0.);
    if (what.r < .99) { c = show(q); }
    if (what.b > .01) { c = mix(c, ripple(q), what.b); }
    if (what.r > .01) { c = mix(c, dance_floor(q), what.r); }
    c += fountains(q) * (1. - what.r);
    let who = textureSampleLevel(stage, linear, q / PIC, 0.).rgb;
    // Coloured smoke at the foot of the stage.
    let m = fbm(vec2f(q.x * .006 + frame.time * .05, q.y * .013 - frame.time * .04));
    let x = abs(q.x - 837.);
    c += mix(duo(false), duo(true), smoothstep(100., 600., x)) * smoothstep(.35, .85, m) * exp(-pow((q.y - 556.) / 50., 2.)) * smoothstep(720., 600., x) * (.02 + .06 * now() + .30 * kick() + .6 * boom(1.)) * (1. - what.r);
    c += beams(q, max(who.r, max(who.g, who.b)));
    if (q.y < 480. && x > 424.) { c += lasers(q) * .8; }
    let fog = cryo(q);
    if (fog > .003) { c = mix(c, (vec3f(.10, .12, .16) + mix(duo(false), duo(true), smoothstep(250., 500., x)) * .60 + FLAME * warmth(q) * .5) * (.55 + .5 * boom(1.2) + .5 * kick()), fog * .62); }
    var heat = textureSampleLevel(fire, linear, q / PIC, 0.);
    if (heat.x > .01) { // tongues with gaps
        let t = frame.time; let a = noise(vec2f(q.x / 11., q.y / 26. + t * 9.)) * .6 + noise(vec2f(q.x / 5., q.y / 12. + t * 14.)) * .4;
        heat.x *= smoothstep(.08, .62, a + min(heat.x, 1.6) * .16) * 1.25;
    }
    c = c * exp(-heat.x * .6) + glowing(heat.rg) + (duo(false) + .10) * heat.b + (duo(true) + .10) * heat.a;
    c += wonder(q);
    c *= master();
    if (master() < .9) { c += textureSampleLevel(stage, linear, q / PIC, 0.).b * pic(lit, q) * vec3f(1., .6, .25) * (1. - master()) * .8; } // only the book glows in the dark
    c += vec3f(.75, .85, 1.) * .05 * boom(5.);
    let gray = dot(c, vec3f(.3, .5, .2));
    c = max(mix(vec3f(gray), c, 1.22), vec3f(0.)) * (1.02 - .30 * boom(.9) - .12 * kick() * go());
    return vec4f(c, 1.);
}
