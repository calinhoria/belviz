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

// A kaleidoscope that keeps flowing out of its own middle.
@group(1) @binding(10) var trail: texture_2d<f32>;
@group(1) @binding(11) var trail_next: texture_storage_2d<rgba16float, write>;
fn folds(k: u32) -> f32 { var n = array<f32, 4>(8., 12., 6., 10.); return n[k]; }
fn wavy(x: f32) -> f32 {
    // Sixteen samples to a point, and a smooth curve between the points.
    let i = clamp(x, 0., 1.) * 14.;
    let n = u32(i) * 16u;
    var a = 0.; var b = 0.;
    for (var k = 0u; k < 16u; k++) { a += wave(n + k); b += wave(n + 16u + k); }
    return clamp(mix(a, b, smoothstep(0., 1., fract(i))) / 10., -1., 1.);
}
fn line(d: f32, w: f32) -> f32 { return smoothstep(w, w * .35, abs(d)); }
// Everything the sound draws at this moment, on black.
fn figure(p: vec2f) -> vec3f {
    let r = length(p);
    let n = folds(part(4u));
    let wedge = PI / n;
    // The angle inside one mirrored slice.
    let turned = atan2(p.y, p.x) + state(28u) * .25;
    let a = abs(turned - 2. * wedge * floor(turned / (2. * wedge) + .5));
    let s = vec2f(cos(a), sin(a)) * r;
    let axis = vec2f(cos(wedge), sin(wedge));
    let w = .0035 + .0035 * r;
    var c = vec3f(0.);
    // The sound itself as a flower.
    let y = .27 + .07 * bass() + .13 * wavy(a / wedge) + .045 * cos(a * n);
    c += (ink(.0) + .08) * line(r - y, w * 1.9) * 2.4;
    c += ink(.0) * smoothstep(0., y, r) * step(r, y) * .10;
    // Rings of petals: arcs of circles that stand on the middle line of a slice, and between two slices.
    for (var i = 0; i < 4; i++) {
        let g = f32(i);
        let l = level(.08 + g * .22);
        let mid = .34 + .27 * g + .05 * l;
        let size = mid * sin(wedge) * (1.05 + .75 * l);
        let on = select(vec2f(mid, 0.), axis * mid, i % 2 == 1);
        let d = length((s - on) * vec2f(1., 1.)) - size;
        let own = ink(f32(i % 2));
        c = max(c, own * (line(d, w * (1. + 1.8 * l)) * (.25 + 2.4 * l) + .30 * l * l * exp(d * 26.) * step(d, 0.)));
        let dot_ = length(s - on) - size * .30 * l;
        let other = ink(f32((i + 1) % 2));
        c = max(c, other * (line(dot_, w * 1.5) * 2.2 + .9 * exp(dot_ * 30.) * step(dot_, 0.)) * l);
    }
    // Thorns between them reach outwards with the high notes.
    let q = vec2f(dot(s, axis), abs(dot(s, vec2f(-axis.y, axis.x))));
    let h = level(.85);
    let tip = .55 + .9 * h;
    let thorn = q.y - .030 * clamp((tip - q.x) / .5, 0., 1.) * smoothstep(.40, .50, q.x);
    c += ink(0.) * line(thorn, w) * step(.42, q.x) * step(q.x, tip) * (.4 + 1.6 * h);
    return c;
}
@compute @workgroup_size(8, 8) fn flow(@builtin(global_invocation_id) id: vec3u) {
    let size = vec2f(1920., 1080.);
    let uv = (vec2f(id.xy) + .5) / size;
    let p = (uv * 2. - 1.) * vec2f(size.x / size.y, -1.);
    let dt = clamp(frame.motion.x, 0., .04);
    // What the beats have left flies out of the middle, turning.
    let b = turn(p, dt * .22 * sin(frame.time * .13)) * (1. - dt * (.62 + .5 * now() + .8 * pulse()));
    let from_ = b * vec2f(size.y / size.x, -1.) * .5 + .5;
    var c = textureSampleLevel(trail, linear, from_, 0.).rgb;
    c = max(c * exp(-dt * .95) - dt * .012, vec3f(0.));
    if (stamp()) { c = max(c, figure(p) * .85); }
    textureStore(trail_next, vec2i(id.xy), vec4f(min(c, vec3f(4.)), 1.));
}
@fragment fn draw(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let p = place(at.xy);
    let old = textureSampleLevel(trail, linear, p * vec2f(frame.size.y / frame.size.x, -1.) * .5 + .5, 0.).rgb;
    let core = exp(-dot(p, p) * 90.) * (.2 + 2.4 * bass());
    return vec4f((old * smoothstep(.15, .9, length(p)) * .42 + figure(p) * (1. + .5 * pulse())) + (ink(1.) + .05) * core, 1.);
}
