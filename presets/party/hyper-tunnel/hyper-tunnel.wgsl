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

// A flight through a tunnel of light that bends, twists and changes its shape.
fn path(z: f32) -> vec2f { return vec2f(sin(z * .11) + .6 * sin(z * .047 + 1.), .7 * cos(z * .083) + .4 * sin(z * .061)) * 2.1; }
fn corner(p: vec2f, n: f32) -> f32 {
    let a = atan2(p.y, p.x) + PI * .5;
    let s = TAU / n;
    return length(p) * cos(a - s * floor(a / s + .5)) / cos(PI / n) * (.5 + .5 * cos(PI / n));
}
fn wide(p: vec2f, k: u32) -> f32 {
    if (k == 0u) { return length(p); }
    if (k == 1u) { return corner(p, 6.); }
    if (k == 2u) { return corner(p, 4.); }
    return corner(p, 3.);
}
@fragment fn draw(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let screen = place(at.xy);
    let t = frame.time;
    let me = trip() * 2.4;
    let here = path(me);
    let ahead = (path(me + .5) - here) * 2.;
    var d = 1.;
    var q = screen;
    let k = part(4u);
    let f = fresh();
    for (var i = 0; i < 6; i++) {
        // Where the middle of the tunnel is at this depth.
        let o = (path(me + d) - here - ahead * d) / (d + .6) * .55;
        q = turn(screen - o, .35 * sin(t * .13) + d * .045 * sin(t * .17));
        var r = wide(q, k);
        if (f < 1.) { r = mix(wide(q, (k + 3u) % 4u), r, f); }
        d = min(mix(d, 1.15 / max(r, .02), .8), 40.);
    }
    let n = 12.;
    let z = me + d;
    let u = (atan2(q.y, q.x) / TAU + .5) * n;
    let v = z * 1.5;
    let cell = vec2f(floor(u), floor(v));
    let e = abs(vec2f(fract(u), fract(v)) - .5) * 2.;
    let m = max(e.x, e.y);
    // Lines keep a width that can be seen from the back of the room.
    let thin = vec2f(.022 + .010 * d, .05 + .026 * d);
    let line = smoothstep(1. - thin * 2., 1. - thin * .7, e);
    let core = smoothstep(1. - thin * .8, vec2f(1.), e);
    // Some of the plates light up with a note, from their edges inwards.
    let pick = hash(cell + 3.);
    let l = level(fract(pick * 7.3));
    let on = step(.60, pick) * l * l * smoothstep(1., .93, m) * (.10 + 1.1 * exp(-(1. - m) * 4.5));
    let side = step(.5, fract(cell.y * .125));
    var c = ink(side) * on * 1.8;
    c += (ink(0.) * line.x + .5 * core.x) * (.10 + .55 * now());
    c += (ink(1.) * line.y + .7 * core.y) * (.22 + 1.5 * bass() * step(.5, fract(cell.y * .25 + .1)) + .25 * now());
    // The beat runs down the tunnel, away from the room.
    let w = (d - .7 - since() * 24.) / (.9 + since() * 5.);
    c += (ink(side) * 1.3 + .35) * exp(-w * w) * exp(-since() * 2.) * (.10 + 1.6 * max(line.x, line.y));
    c *= exp(-d * .10) * 1.7 * smoothstep(.45, 1.5, d);
    // Sparks fly past.
    let far = vec2f(u * 7., z * .55 + hash(vec2f(floor(u * 7.), 5.)) * 9.);
    let spark = hash(floor(far) + 70.);
    let g = fract(far) - vec2f(.5, .5);
    c += vec3f(1., .95, .9) * step(.90, spark) * smoothstep(.32, .0, abs(g.x)) * smoothstep(.10, .0, abs(g.y)) * exp(-d * .16) * (.5 + 1.8 * level(.9)) * smoothstep(.4, 1., d);
    // Light at the end.
    c += ink(.5) * smoothstep(14., 40., d) * (.15 + 1.6 * bass());
    return vec4f(c, 1.);
}
