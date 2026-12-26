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


// The desert city of art at night. The place is three pictures without any fire: lamps on, all lamps off, and only white
// lamps on octopus, Man, ship and domes, which get their colors here. All fire, embers, shells and whirls are a
// simulation; neon, sails, beams, lasers, dust and light on the ground are computed.
struct Bit { move_: vec4f, life: vec4f } // place and speed; age, length of life, kind
@group(1) @binding(10) var lit: texture_2d<f32>;
@group(1) @binding(11) var dark: texture_2d<f32>;
@group(1) @binding(12) var accent: texture_2d<f32>;
@group(1) @binding(13) var parts: texture_2d<f32>; // ground, sky, domes
@group(1) @binding(14) var stage: texture_2d<f32>; // sails, octopus, the Man with his pyramid
@group(1) @binding(20) var<storage, read_write> bits: array<Bit>;
@group(1) @binding(21) var<storage, read> bits_read: array<Bit>;
@group(1) @binding(22) var fire: texture_2d<f32>;  // heat, sparks, two colors of paper and shells
@group(1) @binding(23) var ids: texture_2d<f32>;   // ship, body of the Man
const PIC = vec2f(1672., 941.);
const FOOT = 503.;  // where the pyramid meets the ground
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
    if (second) { return select(select(select(VIOLET, SUN, p == 2u), BLUE, p == 1u), ROSE, p == 0u); }
    return select(select(select(LIME, AQUA, p == 2u), VIOLET, p == 1u), BLUE, p == 0u);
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

// --- fire ---
const BITS = 45056u;
fn pcg(v: u32) -> u32 { let s = v * 747796405u + 2891336453u; let w = ((s >> ((s >> 28u) + 4u)) ^ s) * 277803737u; return (w >> 22u) ^ w; }
var<private> seed: u32;
fn rnd() -> f32 { seed = pcg(seed); return f32(seed >> 8u) / 16777216.; }


fn flame_x(k: u32) -> f32 { let i = k % 6u; return select(select(select(select(select(934., 742., i == 4u), 266., i == 3u), 48., i == 2u), 425., i == 1u), 158., i == 0u); } // four nozzles of the octopus, two pots at the pyramid
fn flame_y(k: u32) -> f32 { let i = k % 6u; return select(select(select(select(select(500., 500., i == 4u), 186., i == 3u), 279., i == 2u), 266., i == 1u), 213., i == 0u); }
fn pot_x(k: u32) -> f32 { let i = k % 6u; return select(select(select(select(select(953., 728., i == 4u), 1052., i == 3u), 640., i == 2u), 1487., i == 1u), 183., i == 0u); } // two barrels, four bowls
fn pot_y(k: u32) -> f32 { let i = k % 6u; return select(select(select(select(select(502., 502., i == 4u), 519., i == 3u), 519., i == 2u), 755., i == 1u), 799., i == 0u); }
fn pot_r(k: u32) -> f32 { return select(select(9., 15., k < 4u), 68., k < 2u); }
// The Man burns after the drop, and through every fourth look.
fn burning() -> f32 { return max(smoothstep(0., .25, drop()) * smoothstep(6.5, 3., drop()), smoothstep(0., .6, since() + state(30u) * f32(beats() % 8u)) * f32(look() == 3u) * go() * .8); }
// Fire whirls dance on the ground beside the pyramid.
fn whirling() -> f32 { return max(smoothstep(.2, 1.2, drop()) * smoothstep(9., 6., drop()), f32(look() == 1u) * go() * smoothstep(0., 1., since() + state(30u) * f32(beats() % 8u))); }
fn whirl_at(side: f32) -> vec2f { return vec2f(837. + side * (225. + 45. * sin(trip() * .32 + side)), 548. + 10. * cos(trip() * .41 + side)); }
// How high the flames go now: a shot on the beat, only when the song is loud.
fn shot(k: u32) -> f32 {
    let s = since(); let b = beats(); let l = look();
    var mine = b % 2u == 0u || go() > .8;
    if (l == 1u) { mine = (k % 2u) == b % 2u; }
    if (l == 2u) { mine = b % 4u == k % 4u; }
    let v = select(0., 1., mine) * smoothstep(.0, .04, s) * exp(-s * 3.4) * go();
    return max(v, 1.02 * smoothstep(0., .05, drop()) * smoothstep(1.5, .6, drop()) * (.8 + .35 * sin(drop() * 23. + f32(k) * 2.))) * master();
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
    if (n >= 54u && n < 60u) { // six shells burst over the desert
        let k = n - 54u; let f = f32(k);
        let d = drop() - .12 - .30 * f;
        let beat_ = beats() % 16u == k * 2u && since() < .2 && go() > .55 && (beats() / 16u) % 2u == 0u;
        if (b.life.z != 4. && ((d >= 0. && d < .25) || beat_)) { // a window, so that no slow frame can miss it
            let w = vec2f(f * 3.7, f32(beats() % 97u));
            let side = select(-1., 1., k % 2u == 0u);
            let c = vec2f(837. + side * (200. + 300. * hash(w)), 60. + 70. * hash(w + 3.));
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
    if (n == 63u) { // two fire whirls
        let j = i / 64u; let side = select(-1., 1., j % 2u == 0u); let u = fract(hash(vec2f(f32(j), 2.)) + t * (.55 + .5 * hash(vec2f(f32(j), 9.)))); let w = whirling();
        let a = f32(j) * 2.4 + t * (15. - 7. * u); let foot = whirl_at(side); let high = 285. * w;
        let bend = 26. * u * sin(t * 1.7 + u * 3.5 + side) + 9. * sin(t * 4.1 + u * 9.);
        let wide = (5. + 25. * pow(u, 1.4)) * (.65 + .5 * hash(vec2f(f32(j), 5.)));
        b.move_ = vec4f(foot.x + bend + sin(a) * wide, foot.y - u * high + cos(a) * wide * .26, cos(a) * 260., -150.);
        b.life = vec4f(u, 1., select(3., 8., w > .03), .55 + .45 * cos(a)); bits[i] = b; return;
    }
    if (n >= 60u && drop() < .25 && (b.life.z != 2. || b.life.x > 1.)) { // embers burst out of the Man
        let a = (rnd() - .5) * 2.6; let v = 200. + 620. * rnd();
        b.move_ = vec4f(837. + (rnd() - .5) * 90., 170. + 220. * rnd(), sin(a) * v, -cos(a) * v * .8);
        b.life = vec4f(0., 2.5 + 3.5 * rnd(), 2., rnd());
    }
    b.life.x += dt;
    if (b.life.x >= b.life.y) {
        b.life.x = rnd() * dt;
        if (n < 30u) {
            let k = n / 5u; let f = shot(k);
            let r = (rnd() - .5) * 2.;
            if (f > .06) {
                let high = select(1., .60, k < 4u); let lean = select(0., -.42 + .30 * f32(k == 1u), k < 4u);
                let v = (110. + 900. * f * (.35 + .65 * rnd())) * high;
                b.move_ = vec4f(flame_x(k) + r * 5., flame_y(k), r * 34. + lean * v, -v);
                b.life.y = (.16 + .42 * rnd()) * (.5 + .7 * f) * (1.15 - .4 * abs(r)); b.life.z = 0.; b.life.w = f;
            } else { b.move_.x = -900.; b.life.y = .02 + .04 * rnd(); b.life.z = 3.; }
        } else if (n < 46u) { // barrels and bowls burn all the time, higher with the bass
            let k = select(2u + (n - 42u), (n - 30u) % 2u, n < 42u); let big = pot_r(k);
            let a = rnd() * TAU; let q = sqrt(rnd());
            b.move_ = vec4f(pot_x(k) + cos(a) * q * big, pot_y(k) + sin(a) * q * big * .15, 0., -40. * rnd());
            b.life = vec4f(b.life.x, (.22 + .72 * rnd() * rnd() + .22 * rnd()) * (1.15 - .75 * q) * (.75 + .3 * bass() + .35 * kick() + .4 * boom(1.)) * select(.75, 1., k < 2u), 7., select(select(.30, .42, k < 4u), 1., k < 2u));
        } else if (n < 54u) { // the burning Man: arms, legs, body, head
            let f = burning();
            if (f > rnd() * .9 + .04) {
                let u = rnd(); let side = select(-1., 1., rnd() > .5); let part = rnd();
                var p = vec2f(side * mix(20., 47., u), mix(245., 393., u));
                if (part < .22) { p = vec2f(side * mix(33., 53., u), mix(172., 262., u)); } else if (part < .50) { p = vec2f((rnd() - .5) * mix(58., 34., u), mix(170., 245., u)); } else if (part < .62) { p = vec2f((rnd() - .5) * 46., mix(124., 166., u)); }
                b.move_ = vec4f(837. + p.x, p.y, 0., -30. * rnd()); b.life = vec4f(b.life.x, (.20 + .55 * rnd()) * (.5 + .8 * f), 7., .46);
            } else { b.move_.x = -900.; b.life.y = .05 + .1 * rnd(); b.life.z = 3.; }
        } else { // embers rise from every fire
            let k = u32(rnd() * 9.); let man = burning() > .2 && k > 5u;
            b.move_ = vec4f(pot_x(k) + (rnd() - .5) * pot_r(k % 6u) * 1.6, pot_y(k) - 25. * rnd(), (rnd() - .5) * 60., -(60. + 170. * rnd() * (.6 + kick())));
            if (man) { b.move_ = vec4f(837. + (rnd() - .5) * 90., 150. + 230. * rnd(), (rnd() - .5) * 90., -(40. + 160. * rnd())); }
            b.life.y = 1.0 + 3.2 * rnd(); b.life.z = select(3., 2., rnd() < .16 + .22 * now()); b.life.w = rnd();
        }
    } else if (b.life.z != 3.) {
        var v = b.move_.zw;
        let p = b.move_.xy;
        if (b.life.z == 0.) {
            let old = b.life.x / b.life.y; let k = n / 5u;
            let at = p / 21. + vec2f(f32(k) * 7., t * 6.); let fine = p / 8. + vec2f(3., t * 9.);
            let roll = vec2f(noise(at) - .5, noise(at + 31.) - .5) * 2. + 1.2 * vec2f(noise(fine) - .5, noise(fine + 17.) - .5);
            v += (vec2f(roll.x * 5200. * (.10 + old) + (flame_x(k) - p.x) * 22. * old, -(200. + 900. * b.life.w) * (.12 + 1.05 * hash(vec2f(f32(i % 8191u), 5.))) + roll.y * 900.) - v * 3.1) * dt;
        } else if (b.life.z == 7.) { // flames that lick up out of a pot
            let old = b.life.x / b.life.y; let w = b.life.w; let g = pow(w, .6);
            let at = p / (46. * g) + vec2f(0., t * 3.2 / g); let fine = p / (17. * g) + vec2f(3., t * 6. / g);
            let roll = vec2f(noise(at) - .5, noise(at + 31.) - .5) * 2. + 1.1 * vec2f(noise(fine) - .5, noise(fine + 17.) - .5);
            let k = select(select(2u + (n - 42u), (n - 30u) % 2u, n < 42u), 9u, n >= 46u); let pull = select(0., (pot_x(k) - p.x) * 2.6 * old / g, k < 9u);
            v += (vec2f(roll.x * 400. * (.12 + old) * select(.45, 1., w > .9) + pull, -(190. + 400. * hash(vec2f(f32(i % 8191u), 5.))) + roll.y * 160.) * g - v * 1.) * min(dt * 7., 1.);
        } else if (b.life.z == 1.) { v += (vec2f(0., 520.) - v * 1.25) * dt; }
        else if (b.life.z == 4.) { v *= 1.;
        } else {
            let at = p / 90. + vec2f(t * .2, 0.);
            v += (vec2f((noise(at) - .5) * 190. + 14., -34. + (noise(at + 9.) - .5) * 130.) - v) * dt * 1.3; // the wind takes the embers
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
    } else if (b.life.z == 7.) {
        wide = b.life.w * (13. * pow(1. - old, .6) + 3.); long = wide * (1.25 + .8 * old);
        out.heat = vec4f(.0125 * pow(1. - old, .8) * smoothstep(0., .22, old) / pow(b.life.w, .9), 0., 0., 0.);
    } else if (b.life.z == 8.) {
        wide = 2.2 + 4.5 * old; long = wide * 2.;
        out.heat = vec4f(.20 * smoothstep(1., .55, old) * (.25 + b.life.w) * whirling(), .02, 0., 0.);
    } else {
        wide = .75 + .5 * b.life.w; long = wide + speed * .01;
        out.heat = vec4f(0., pow(1. - old, .7) * smoothstep(0., .05, old) * (.35 + .65 * noise(vec2f(frame.time * 6., f32(i)))) * 1.1, 0., 0.);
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
fn flicker(k: f32) -> f32 { return .75 + .45 * noise(vec2f(frame.time * 7., k * 9.)) + .35 * kick() + .3 * boom(1.); }
fn warmth(q: vec2f) -> f32 { // light of the fires on the things around
    var sum = 0.;
    for (var k = 0u; k < 6u; k++) { let f = shot(k); let o = (q - vec2f(flame_x(k) - 20. * f, flame_y(k) - 12. - 55. * f)) / 95.; sum += f * .85 / (1. + dot(o, o)); }
    for (var k = 0u; k < 6u; k++) { let big = k < 2u; let o = (q - vec2f(pot_x(k), pot_y(k) - select(12., 60., big))) / select(38., 120., big); sum += select(.35, .55, big) * flicker(f32(k)) / (1. + dot(o, o)); }
    let o = (q - vec2f(837., 260.)) * vec2f(1., .7) / 120.; sum += burning() * .9 * flicker(7.) / (1. + dot(o, o));
    for (var i = -1; i < 2; i += 2) { let w = whirl_at(f32(i)); let u = (q - w + vec2f(0., 100.)) / 95.; sum += whirling() * .45 / (1. + dot(u, u)); }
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
// How things are lit: a ring from the Man on the beat, the two halves in turn, a run of columns, or the notes.
fn wash(k: u32, q: vec2f) -> f32 {
    let r = length((q - vec2f(837., 330.)) * vec2f(1., 1.)) / 760.;
    let s = since(); let b = beats();
    let shock = 2.0 * exp(-pow((r - drop() * 1.1) / .16, 2.)) * smoothstep(1.6, .8, drop());
    if (k == 0u) { return 1.7 * exp(-pow((r - s * 2.8) / .22, 2.)) * smoothstep(0., .03, s) * exp(-s * 1.2) + shock; }
    if (k == 1u) { let mine = (q.x > 837.) == (b % 2u == 0u); return select(.03, 1.4 * exp(-s * 4.0), mine) + shock; }
    if (k == 2u) { let n = floor(abs(q.x - 837.) / 82.); let h = (u32(n) + 8u * 64u - tick(4u) % 8u) % 4u; return select(.03, 1.6 * exp(-after(4u) * 1.3), h == 0u) + shock; }
    // The notes climb the walls.
    let x = abs(q.x - 837.) / 700.; let up = (570. - q.y) / 420.; let v = level(clamp(x, 0., 1.) * .9);
    return 1.5 * smoothstep(.08, -.10, up - v * 1.05) * (.4 + .9 * kick()) + shock;
}
// The sails are nets of small lamps.
fn sails(q: vec2f, tone: f32, on: vec3f) -> vec3f {
    let o = (q - vec2f(1432., 215.)); let bend = vec2f(o.x + o.y * .10, o.y + 12. * sin(o.x * .021));
    let id = floor(bend / 6.); let m = fract(bend / 6.) - .5; let lamp_ = exp(-dot(m, m) * 11.);
    let c = graphics(vec2f(832., 480.) + (id * 6. + 3.) * vec2f(.92, .62), true);
    return (c * (.45 + 1.7 * lamp_) * 1.7 + on * (.25 + .4 * now()) + mix(duo(false), duo(true), .5 + .5 * sin(o.x * .02 + trip())) * .10) * (.55 + .8 * tone);
}
// Neon tubes of the Man: they fill up with the notes, run, or jump; when he burns they glow like coal.
fn man(q: vec2f, on: vec3f, tube: vec3f, tone: f32) -> vec3f {
    let up = (395. - q.y) / 273.; let l = look(); let s = since(); let x = abs(q.x - 837.);
    let lum = max(tube.b, max(tube.r, tube.g));
    var v = 0.; var tint = .0;
    if (l == 0u) { v = .35 + 1.5 * exp(-pow((up - 1.15 + s * 2.6) / .16, 2.)) + .7 * kick(); tint = smoothstep(.2, .8, fract(up * 1.5 - trip() * .35)); }
    else if (l == 1u) { v = .22 + 1.5 * smoothstep(.04, -.04, up - .06 - (.5 * level(.02) + .55 * level(.35))); tint = smoothstep(.3, .9, up); }
    else if (l == 2u) { let k = u32(floor(up * 7.) + 16.); v = .22 + 1.5 * f32((k + tick(4u)) % 3u == 0u) * exp(-after(4u) * .8); tint = f32(k % 2u); }
    else { v = .5 + 1.2 * kick(); tint = step(.5, fract(f32(beats()) * .5)); }
    v = mix(.75 + .4 * bass(), v, go()) + 1.4 * boom(1.);
    let f = burning();
    let neon = lum * (mix(duo(false), duo(true), tint) * 1.9 + .10) * v;
    return mix(neon, lum * vec3f(1., .20, .02) * (.8 + .7 * noise(q * .08 + vec2f(0., frame.time * 2.))), f * .85) + tone * mix(duo(false), duo(true), tint) * .30 * v + tone * FLAME * f * .8;
}
// Wheels with lamps in the spokes turn.
fn bikes(q: vec2f) -> f32 {
    var o = (q - vec2f(402., 625.)) / vec2f(36., 37.);
    if (q.x > 837.) { o = (q - vec2f(select(1444., 1361., q.x < 1400.), 624.)) / vec2f(22., 39.); }
    if (dot(o, o) > 1.15) { return 1.; }
    return .25 + 1.7 * pow(.5 + .5 * cos(atan2(o.y, o.x) * 3. - trip() * 5.), 3.);
}
// The octopus moves its arms a little.
fn wriggle(q: vec2f) -> vec2f {
    if (q.x > 470. || q.y > 420. || q.y < 170.) { return q; }
    let w = smoothstep(470., 430., q.x) * smoothstep(170., 215., q.y) * smoothstep(420., 330., q.y) * smoothstep(20., 90., abs(q.x - 268.));
    return q + vec2f(sin(q.y * .045 + trip() * 1.3), .6 * cos(q.x * .05 + trip() * 1.1)) * w * (1.6 + 2.6 * now() + 2. * kick());
}
fn show(q0: vec2f) -> vec3f {
    let q = wriggle(q0);
    let on = pic(lit, q); let off = pic(dark, q); let white = pic(accent, q);
    let who = textureSampleLevel(stage, linear, q / PIC, 0.).rgb;
    let what = textureSampleLevel(parts, linear, q / PIC, 0.).rgb;
    let deck = textureSampleLevel(ids, linear, q / PIC, 0.).rg;
    let t = frame.time; let x = abs(q.x - 837.); let heat = warmth(q); let g = go();
    let more = max(on - off * .5, vec3f(0.)); let tone = dot(white, vec3f(.3, .55, .15));
    let rest = clamp(1. - who.r - who.g - who.b - what.r - what.g - what.b - deck.r, 0., 1.);
    let one = duo(false); let two = duo(true);
    var c = vec3f(0.);
    if (rest > .01) { // lounges, lanterns, bicycles
        let own = noise(vec2f(t * 4., floor(q.x / 60.) * 7. + floor(q.y / 90.) * 13.)) - .5;
        var v = .50 + .20 * now() + .14 * kick() + .26 * own;
        if (x < 372. && q.y < 530.) { // the lanterns run along the avenue
            let n = u32(floor(log(max(x, 20.) / 20.) * 5.) + 64.);
            v = mix(.8, .25 + 2.0 * exp(-after(4u) * .7) * f32((n + 1024u - tick(4u) % 1024u) % 4u == 0u), g) + 1.3 * boom(1.);
        }
        let cold = smoothstep(.0, .06, max(on.b, on.g * .8) - on.r * .75) + smoothstep(.02, .10, min(on.r, on.b) - on.g * 1.6) * step(1300., q.x);
        let bike = clamp(cold, 0., 1.) * f32((q.x > 262. && q.x < 442. && q.y > 535. && q.y < 668.) || (q.x > 1335. && q.x < 1472. && q.y > 525. && q.y < 672.));
        c = more * mix(v, (.4 + .5 * now() + 1.1 * kick()) * bikes(q), bike);
        c += off * (vec3f(.05, .05, .08) + FLAME * heat * 2.6 + mix(one, two, smoothstep(450., 800., x)) * (.03 + .10 * now() + .9 * kick() * g + 1.2 * boom(1.4)));
        // Fire inside the two barrels.
        let k = select(0u, 1u, q.x > 837.); let o = q - vec2f(pot_x(k), pot_y(k) - 3.); let rx = select(82., 80., k == 1u);
        if (abs(o.x) < rx + 6. && o.y > -18.) {
            let inside = smoothstep(1.05, .85, length(o / vec2f(rx, 14.)));
            let hole = smoothstep(.0040, .0008, dot(on, vec3f(.4))) * step(26., o.y) * smoothstep(rx - 8., rx - 20., abs(o.x)) * smoothstep(105., 80., o.y);
            c = mix(c, vec3f(1.2, .42, .06) * flicker(f32(k)) * (.6 + .7 * noise(q * .06 + vec2f(0., t * 4.))), max(inside, hole));
        }
    }
    if (what.g > .01) {
        let id = floor(q / 15.); let h = hash(id); let p = (id + .2 + .6 * vec2f(hash(id + 4.), hash(id + 9.))) * 15.;
        let star = vec3f(.8, .87, 1.) * step(.80, h) * exp(-dot(q - p, q - p) * 1.5) * (.35 + .25 * sin(t * (1. + 2. * h) + h * 90.));
        let haze = mix(one, two, smoothstep(0., 700., x)) * exp((q.y - 505.) / 75.) * (.05 + .12 * now() + .30 * kick() * g + .5 * boom(1.)) * (.4 + 1.2 * fbm(q * vec2f(.004, .012) + vec2f(t * .06, 0.)));
        c += (on * mix(2.4, 1.1, g) + star + haze) * what.g;
        // Smoke over the fires, lit from below.
        if (q.y < 430.) { let smoke = smoothstep(430., 230., q.y) * smoothstep(.48, .85, fbm(q * .008 + vec2f(-t * .10, t * .22))); c += smoke * (FLAME * heat * .30 + haze * .2) * what.g; }
    }
    let beat_ = mix(.35 + .4 * now(), wash(look(), q) * .9 + .25 * now(), g) + 1.2 * boom(1.);
    if (what.b > .01) { // domes: their nets of tubes jump
        let left = q.x < 837.; let n = u32(floor(x / 60.));
        let v = mix(.5 + .5 * bass(), .22 + 1.5 * kick() * f32(((beats() % 2u) == 0u) == left) + .7 * exp(-after(4u) * .8) * f32((n + tick(4u)) % 2u == 0u), g) + 1.3 * boom(1.);
        let tint = select(two, one, left) + .04;
        c += (dot(more, vec3f(.4)) * tint * 2.6 + tone * tint * .7 + on * .12) * v * what.b;
    }
    if (who.g > .01) { // copper, with fire on it, and eyes that glow with the bass
        let eye = max(exp(-dot(q - vec2f(290., 248.), q - vec2f(290., 248.)) / 170.), exp(-dot((q - vec2f(330., 257.)) * vec2f(1.5, 1.), (q - vec2f(330., 257.)) * vec2f(1.5, 1.)) / 130.));
        let copper = vec3f(1., .36, .10) * tone;
        c += (copper * (.16 + .16 * now() + .35 * kick() + heat * 2.0) + more * (.34 + .25 * now()) + tone * mix(one, two, smoothstep(150., 400., q.y)) * beat_ * mix(.55, .16, smoothstep(420., 260., q.y))
            + eye * mix(vec3f(1., .45, .05), vec3f(1., .10, .02), g) * (.4 + 1.6 * bass() * (.5 + kick()) + 2. * boom(.7))) * who.g;
    }
    if (who.b > .01) {
        if (q.y < 396.) { c += man(q, on, more, tone) * who.b; }
        else { c += (more * (.45 + .3 * now() + .5 * kick()) + tone * mix(two, one, smoothstep(500., 380., q.y)) * beat_ * .9 + tone * FLAME * heat * 1.6 + tone * .015) * who.b; }
    }
    if (deck.r > .01) { // the ship: lines of neon run along the hull
        let run = .3 + mix(.4, 1.5 * pow(.5 + .5 * cos((q.x * .012 + q.y * .006 + trip() * .55) * TAU), 4.) + .8 * kick(), g) + 1.2 * boom(1.);
        let lum = dot(more, vec3f(.35)); let tint = mix(one, two, smoothstep(330., 430., q.y));
        c += (mix(more, lum * tint * 2.6, .75) * run + tone * tint * beat_ * .7 + tone * .012) * deck.r;
    }
    if (who.r > .01) { c += sails(q + vec2f(2.5, 1.5) * sin(q.y * .04 + trip() * 1.4), tone, on) * who.r; }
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
fn roof(i: u32) -> vec2f { return vec2f(837. - 150. - 34. * f32(i), 494.); }
fn beams(q: vec2f, solid: f32) -> vec3f {
    let l = look(); let g = go();
    let white = vec3f(1.) * (.18 * boom(2.5) + .02 * kick());
    let ca = duo(false) + white; let cb = duo(true) + white;
    let x = q.x - 837.; let side = select(-1., 1., x > 0.);
    var c = vec3f(0.);
    // From the ground behind the pyramid into the sky.
    if (q.y < 497.) {
        for (var i = 0u; i < 12u; i++) {
            let sd = select(1., -1., i < 6u); let f = roof(i % 6u);
            let o = q - vec2f(837. + sd * (837. - f.x), f.y);
            let slow = sd * (-.10 + .13 * f32(i % 6u)) + .2 * sin(trip() * .3 + f32(i));
            let v = ray(o, mix(slow, aiming(f32(i % 6u), sd), g), 3.2, .040) * 1.1 + exp(-dot(o, o) / 22.) * 1.6;
            if (v < .001) { continue; }
            c += select(ca, cb, i % 2u == 1u) * v * lamp(i, l) * (1. - solid * .85);
        }
    }
    // From behind octopus and ship.
    if (g > .02 && q.y < 545.) {
        for (var i = 0u; i < 8u; i++) {
            let sd = select(-1., 1., i > 3u); let k = f32(i % 4u); let o = vec2f(x - sd * (440. + 95. * k), q.y - 500.);
            let v = ray(o, aiming(k, sd) * .7, 3.6, .042) * .70 + exp(-dot(o, o) / 30.) * 1.6;
            if (v < .001) { continue; }
            c += select(cb, ca, i % 2u == 1u) * v * lamp(i + 3u, (l + 1u) % 4u) * g * (1. - solid * .8);
        }
    }
    return c * (.30 + 1.1 * fbm(q * vec2f(.006, .008) + vec2f(frame.time * .12, frame.time * .08)));
}
// Cold smoke shot straight up: at the drop, and at the start of every sixteen beats.
fn cryo_time() -> f32 { return min(drop(), select(9., since() + state(30u) * f32(beats() % 16u), go() > .5 && (beats() / 16u) % 2u == 1u)); }
fn cryo(q: vec2f) -> f32 {
    let s = cryo_time();
    if (s > 2.4 || q.y > 504.) { return 0.; }
    let x = abs(q.x - 837.);
    var d = 0.;
    for (var i = 0; i < 3; i++) {
        let up = 503. - q.y;
        let top = 270. * (1. - exp(-s * 4.2));
        let wide = 4. + up * .13 + 12. * s;
        let o = (x - 128. - 190. * f32(i) - (noise(vec2f(up * .02 - s * 7., f32(i) * 5.)) - .5) * up * .16) / wide;
        let puff = fbm(vec2f(x * .035 + f32(i) * 9., up * .028 - s * 11.));
        d += exp(-o * o * 1.6) * smoothstep(.22, .62, puff + .22 * exp(-o * o)) * smoothstep(top, top * .55, up) * smoothstep(up * .0035 + .95, up * .0015 + .25, s - up * .0016);
    }
    return clamp(d, 0., 1.) * smoothstep(0., .04, s);
}
fn lasers(q: vec2f) -> vec3f { // two fans of thin lines from the feet of the Man
    let p = (beats() / 16u) % 4u;
    let v = go() * (.35 + 1.0 * kick() + 1.2 * boom(.8)) * f32(p < 9u);
    if (v < .01) { return vec3f(0.); }
    var c = vec3f(0.);
    for (var i = 0; i < 2; i++) {
        let side = select(1., -1., i == 0);
        let o = (q - vec2f(837. + side * 62., 398.)) * vec2f(side, -1.);
        let r = length(o);
        if (o.x < 2.) { continue; }
        let mid = .55 + .34 * sin(trip() * 1.4 + f32(i) * PI);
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
fn ground(q: vec2f) -> vec3f { // cracked desert floor
    let off = pic(dark, q); let on = pic(lit, q); let t = frame.time; let g = go();
    let clay = dot(off, vec3f(.4, .4, .2)) * 9.;
    let deep = max(q.y - 470., 20.); let z = 300. / deep; let x = q.x - 837.;
    let p = vec2f(x / 420. * z, z);
    let side = mix(duo(false), duo(true), smoothstep(-300., 300., x));
    var c = off * vec3f(.10, .09, .13) + on * .16 + clay * FLAME * warmth(q) * .50;
    // Light of the show from the avenue, the ship and the domes.
    c += clay * side * exp(-(q.y - FOOT) / 120.) * (.06 + .16 * now() + .65 * kick() * g + 1.0 * boom(1.));
    let n = beats(); let e = smoothstep(0., .16, since());
    for (var i = 0; i < 4; i++) { // moving lamps
        let k = f32(i); let w0 = vec2f(hash(vec2f(k, f32((n + 510u) % 128u))), hash(vec2f(k + 9., f32((n + 510u) % 128u)))); let w1 = vec2f(hash(vec2f(k, f32((n + 511u) % 128u))), hash(vec2f(k + 9., f32((n + 511u) % 128u))));
        var w = mix(w0, w1, e); w = mix(vec2f(.5 + .4 * sin(trip() * .5 + k * 2.1), .5 + .4 * cos(trip() * .37 + k * 1.7)), w, g);
        let o = (p - vec2f((w.x - .5) * 2.4 + (k - 1.5) * .35, .85 + 2.3 * w.y)) * vec2f(1., .62) / .40; let d = length(o);
        if (d > 1.25) { continue; }
        let gobo = .45 + .8 * smoothstep(-.1, .2, cos(d * 14. - trip() * 3.));
        c += clay * duo(i % 2 == 1) * smoothstep(1.2, .7, d) * gobo * (.06 + .14 * now() + g * (.25 + .8 * kick()) + .8 * boom(1.)) * .8;
    }
    // Rings of light run out from the pyramid.
    let r = length(p - vec2f(0., 7.)) / 6.4; let s = since();
    c += clay * duo(false) * (exp(-pow((r - s * 2.2) / .06, 2.)) * exp(-s * 1.6) * g + 2. * exp(-pow((r - drop() * 1.0) / .12, 2.)) * boom(.8));
    return c;
}
@fragment fn draw(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let q = at.xy / frame.size * PIC;
    let what = textureSampleLevel(parts, linear, q / PIC, 0.);
    var c = vec3f(0.);
    if (what.r < .99) { c = show(q); }
    if (what.r > .01) { c = mix(c, ground(q), what.r); }
    let who = textureSampleLevel(stage, linear, q / PIC, 0.).rgb;
    // Dust of the desert drifts over the ground.
    let m = fbm(vec2f(q.x * .005 - frame.time * .10, q.y * .016 - frame.time * .02));
    let x = abs(q.x - 837.);
    c += mix(duo(false), duo(true), smoothstep(100., 600., x)) * smoothstep(.35, .85, m) * exp(-pow((q.y - 512.) / 40., 2.)) * (.05 + .10 * now() + .30 * kick() * go() + .6 * boom(1.)) * smoothstep(836., 700., x);
    c += FLAME * warmth(q) * .12 * smoothstep(.30, .85, m) * exp(-pow((q.y - 500.) / 90., 2.));
    c += beams(q, max(who.r, max(who.g, who.b)));
    if (q.y < 470. && x > 62.) { c += lasers(q) * .8 * (1. - .85 * max(max(who.g, who.r), textureSampleLevel(ids, linear, q / PIC, 0.).r)); }
    let fog = cryo(q);
    if (fog > .003) { c = mix(c, (vec3f(.10, .12, .16) + mix(duo(false), duo(true), smoothstep(250., 500., x)) * .60 + FLAME * warmth(q) * .5) * (.55 + .5 * boom(1.2) + .5 * kick()), fog * .62); }
    c *= master();
    if (master() < .9) { // only fires, stars and the eyes of the octopus are left
        c += (pic(lit, q) * what.g * 2.5 + pic(dark, q) * FLAME * warmth(q) * 2.) * (1. - master());
    }
    var heat = textureSampleLevel(fire, linear, q / PIC, 0.);
    if (heat.x > .01) { // tongues with gaps
        let t = frame.time; let a = noise(vec2f(q.x / 11., q.y / 26. + t * 9.)) * .6 + noise(vec2f(q.x / 5., q.y / 12. + t * 14.)) * .4;
        heat.x *= smoothstep(.08, .62, a + min(heat.x, 1.6) * .16) * 1.25;
    }
    c = c * exp(-heat.x * .6) + glowing(heat.rg) + (duo(false) + .10) * heat.b + (duo(true) + .10) * heat.a;
    c += vec3f(.75, .85, 1.) * .05 * boom(5.);
    let gray = dot(c, vec3f(.3, .5, .2));
    c = max(mix(vec3f(gray), c, 1.22), vec3f(0.)) * (1.02 - .30 * boom(.9) - .12 * kick() * go());
    return vec4f(c, 1.);
}
