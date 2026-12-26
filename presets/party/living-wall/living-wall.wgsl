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

// The wall is made of blocks. They push out into the room, with light behind them.
const SIDE = .25;
const FAR = 3.;
fn shape(k: u32, id: vec2f) -> f32 {
    let c = (id + .5) * SIDE;
    if (k == 0u) {
        // Columns of the spectrum, low notes in the middle.
        let l = level(abs(c.x) / 1.85);
        return smoothstep(.12, -.12, abs(c.y) - l * 1.05) * (.25 + .75 * l);
    }
    if (k == 1u) {
        // A ring runs out from the middle on every beat.
        let d = (length(c) - since() * 3.4) * 3.2;
        return exp(-d * d) * exp(-since() * .8) + .45 * bass() * smoothstep(.75, .1, length(c));
    }
    if (k == 2u) {
        // Every block has a note of its own.
        let l = level(hash(id + 17.));
        return l * l * 1.05;
    }
    // A slow swell from side to side.
    let w = .5 + .5 * sin(c.x * 2.4 + c.y * 1.7 - trip() * 1.9);
    return w * w * (.30 + .75 * now()) + .35 * pulse() * step(.5, fract((id.x + id.y + f32(beats())) * .5));
}
fn tall(id: vec2f) -> f32 {
    let k = part(4u);
    let f = fresh();
    var h = shape(k, id);
    if (f < 1.) { h = mix(shape((k + 3u) % 4u, id), h, f); }
    return clamp(h, .015, 1.15) * .95;
}
@fragment fn draw(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let p = place(at.xy);
    let t = frame.time;
    let eye = vec2f(.85 * sin(t * .23), .45 * sin(t * .31));
    let dir = p - eye;
    // Cell by cell from the front of the tallest block to the wall.
    var s = (FAR - 1.1) / FAR;
    var id = floor((eye + dir * s) / SIDE);
    let go = sign(dir);
    let next = 1. / max(abs(dir), vec2f(1e-5));
    var side = 0;
    var c = vec3f(0.);
    let drift = t * .05;
    for (var i = 0; i < 14; i++) {
        let edge = ((id + .5 + .5 * go) * SIDE - eye) / select(dir, vec2f(1e-5), abs(dir) < vec2f(1e-5));
        let leave = min(min(edge.x, edge.y), 1.);
        let h = tall(id);
        let front = (FAR - h) / FAR;
        let mid = (id + .5) * SIDE;
        // One color or the other, hardly ever between them.
        let tint = ink(smoothstep(.42, .58, abs(fract(.12 * hash(id) + .19 * length(mid) + drift) * 2. - 1.)));
        if (s > front && i > 0) {
            // The side of a block: the light comes from the gap behind it.
            let z = FAR * (1. - s);
            let depth = clamp(z / max(h, .02), 0., 1.);
            let w = eye + dir * s;
            let q = abs(fract(select(w.x, w.y, side == 0) / SIDE) * 2. - 1.);
            let face = select(.45, 1., side == 0);
            c = tint * face * (.015 + 2.6 * pow(1. - depth, 2.6) * min(1., h * 2.2)) * (1. - .55 * q * q) + tint * smoothstep(.022, .0, h - z) * (.25 + 1.4 * h);
            break;
        }
        if (front <= leave) {
            let w = eye + dir * front;
            let f = fract(w / SIDE);
            let q = abs(f * 2. - 1.);
            let m = max(q.x, q.y);
            // Taller neighbours throw their light on this one.
            let l = tall(id + vec2f(-1., 0.)) - h; let r = tall(id + vec2f(1., 0.)) - h;
            let d = tall(id + vec2f(0., -1.)) - h; let u = tall(id + vec2f(0., 1.)) - h;
            let spill = max(l, 0.) * exp(-f.x * 3.6) + max(r, 0.) * exp(-(1. - f.x) * 3.6) + max(d, 0.) * exp(-f.y * 3.6) + max(u, 0.) * exp(-(1. - f.y) * 3.6);
            // Satin black with one lamp passing over it.
            let a = w - vec2f(1.5 * sin(t * .5), .7 * cos(t * .41));
            let sheen = exp(-dot(a, a) * 2.2) * (.05 + .10 * h) * (.4 + f.y);
            let line = smoothstep(.90, .95, m) * smoothstep(1., .975, m);
            c = tint * spill * spill * 2.0 + tint * sheen * .5 + tint * h * h * (.02 + .30 * f.y * f.y * f.y) * (1. + pulse());
            c += (tint + .06) * line * (.02 + 3.6 * h * h);
            c *= smoothstep(1., .98, m);
            break;
        }
        if (leave >= 1.) { break; }
        s = leave;
        if (edge.x < edge.y) { id.x += go.x; side = 0; } else { id.y += go.y; side = 1; }
    }
    return vec4f(c * (.85 + .5 * pulse()), 1.);
}
