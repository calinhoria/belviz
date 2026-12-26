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

// Five neon people dance on the floor of the room, a new move on every beat, and leave their light behind.
@group(1) @binding(10) var trail: texture_2d<f32>;
@group(1) @binding(11) var trail_next: texture_storage_2d<rgba16float, write>;
struct Dancer { bone: array<vec4f, 11>, head: vec4f, box: vec4f, tint: vec4f }
@group(1) @binding(12) var<storage, read_write> crew: array<Dancer, 5>;
const FLOOR = -.80;
// Hip x, crouch, lean, then left and right: upper arm, forearm, thigh, shin. Angles from hanging down, outwards.
const MOVES = array<array<f32, 11>, 12>(
    array<f32, 11>(.05, .05, .06, 2.5, 2.9, .5, 1.9, .16, .06, .30, .02),
    array<f32, 11>(-.05, .05, -.06, .5, 1.9, 2.5, 2.9, .30, .02, .16, .06),
    array<f32, 11>(.0, .14, .0, 1.5, 2.9, 1.5, 2.9, .55, -.10, .55, -.10),
    array<f32, 11>(.0, .0, .0, 2.8, 3.1, 2.8, 3.1, .12, .06, .12, .06),
    array<f32, 11>(.09, .04, -.16, 2.25, 2.35, .55, -.7, .06, .02, .50, .36),
    array<f32, 11>(-.09, .04, .16, .55, -.7, 2.25, 2.35, .50, .36, .06, .02),
    array<f32, 11>(.03, .08, .05, 1.7, .4, 1.3, 2.7, .95, -.35, .16, .05),
    array<f32, 11>(-.03, .08, -.05, 1.3, 2.7, 1.7, .4, .16, .05, .95, -.35),
    array<f32, 11>(.0, .18, .10, .9, -1.1, .9, -1.1, .62, -.16, .40, -.05),
    array<f32, 11>(.06, .02, .10, 1.55, 1.6, 1.55, 1.6, .20, .10, .34, .16),
    array<f32, 11>(-.06, .10, -.12, 2.9, 2.2, 1.1, 2.4, .45, .0, .25, -.12),
    array<f32, 11>(.0, .06, .0, .75, 2.3, .75, 2.3, .30, .10, .30, .10));
fn limb(from_: vec2f, a: f32, side: f32, long: f32) -> vec2f { return from_ + vec2f(sin(a) * side, -cos(a)) * long; }
@compute @workgroup_size(1) fn pose() {
    let s = since();
    // Fast into the move, a little too far, and back.
    let k = clamp(s / .26, 0., 1.);
    let ease = 1. - pow(1. - k, 3.) + .10 * sin(k * PI) * (1. - k);
    for (var i = 0u; i < 5u; i++) {
        let b = beats() + 4096u;
        // Now and then all do the same; otherwise each one has moves of their own.
        let together = (beats() / 8u) % 3u == 1u;
        let seed = select(f32(i) * 7. + 1., 2., together);
        let m0 = u32(hash(vec2f(f32((b - 1u) % 64u), select(f32(i) * 7. + 1., 2., (((beats() + 23u) / 8u - 2u) % 3u == 1u && beats() % 8u != 0u) || together))) * 11.99);
        let m1 = u32(hash(vec2f(f32(b % 64u), seed)) * 11.99);
        var v: array<f32, 11>;
        var moves = MOVES;
        for (var j = 0; j < 11; j++) { v[j] = mix(moves[m0][j], moves[m1][j], ease); }
        let sway = sin(frame.time * 1.9 + f32(i) * 1.7) * .03;
        var sizes = array<f32, 5>(.88, .98, 1.08, .95, .89); let size = sizes[i];
        var spots = array<f32, 5>(-1.34, -.70, .0, .70, 1.34); let x = spots[i];
        let hip = vec2f(v[0] + sway, 0.);
        let lean = v[2] + sway * .8;
        let neck = hip + vec2f(sin(lean), cos(lean)) * .40;
        let across = vec2f(cos(lean), -sin(lean));
        let bounce = .03 * cos(clamp(s, 0., .5) * TAU * 2.) * exp(-s * 4.);
        var q: array<vec2f, 12>;
        q[0] = neck - across * .135; q[1] = neck + across * .135;
        q[2] = limb(q[0], v[3] + lean, -1., .205); q[3] = limb(q[2], v[4], -1., .20);
        q[4] = limb(q[1], v[5] - lean, 1., .205); q[5] = limb(q[4], v[6], 1., .20);
        q[6] = hip + vec2f(-.062, 0.); q[7] = hip + vec2f(.062, 0.);
        q[8] = limb(q[6], v[7] + v[1], -1., .30); q[9] = limb(q[8], v[8] - v[1], -1., .31);
        q[10] = limb(q[7], v[9] + v[1], 1., .30); q[11] = limb(q[10], v[10] - v[1], 1., .31);
        // The lower foot stands on the floor; a strong beat lifts them off it.
        let low = min(q[9].y, q[11].y);
        let j = clamp(s / .36, 0., 1.);
        let jump = select(0., .15 * 4. * j * (1. - j), (beats() + i) % 4u == 0u) * smoothstep(.35, .8, now());
        let base = vec2f(x, FLOOR + .04 + jump + bounce * .5);
        for (var j = 0; j < 12; j++) { q[j] = base + (q[j] - vec2f(0., low)) * size; }
        let head = base + (neck + vec2f(sin(lean * 1.6), cos(lean * 1.6)) * .155 - vec2f(0., low)) * size;
        let n = base + (neck - vec2f(0., low)) * size;
        let h = base + (hip - vec2f(0., low)) * size;
        var d: Dancer;
        d.bone[0] = vec4f(n, h);
        d.bone[1] = vec4f(q[0], q[1]);
        d.bone[2] = vec4f(q[0], q[2]); d.bone[3] = vec4f(q[2], q[3]);
        d.bone[4] = vec4f(q[1], q[4]); d.bone[5] = vec4f(q[4], q[5]);
        d.bone[6] = vec4f(q[6], q[8]); d.bone[7] = vec4f(q[8], q[9]);
        d.bone[8] = vec4f(q[7], q[10]); d.bone[9] = vec4f(q[10], q[11]);
        d.bone[10] = vec4f(q[6], q[7]);
        d.head = vec4f(head, .078 * size, size);
        d.box = vec4f(h + vec2f(0., .10 * size), vec2f(.62, .95) * size);
        d.tint = vec4f(ink(select(0., 1., i % 2u == 1u)), .60 + .80 * level(.04 + .22 * f32(i)));
        crew[i] = d;
    }
}
fn stick(p: vec2f, b: vec4f, r0: f32, r1: f32) -> f32 {
    let u = b.zw - b.xy; let v = p - b.xy;
    let h = clamp(dot(v, u) / max(dot(u, u), 1e-5), 0., 1.);
    return length(v - u * h) - mix(r0, r1, h);
}
fn melt(a: f32, b: f32, k: f32) -> f32 { let h = max(k - abs(a - b), 0.) / k; return min(a, b) - h * h * k * .25; }
fn body(p: vec2f, i: u32) -> f32 {
    let far = abs(p - crew[i].box.xy) - crew[i].box.zw;
    if (max(far.x, far.y) > 0.) { return .3 + max(far.x, far.y); }
    let s = crew[i].head.w;
    var d = stick(p, crew[i].bone[0], .084 * s, .050 * s);
    d = melt(d, stick(p, crew[i].bone[1], .040 * s, .040 * s), .06);
    d = melt(d, stick(p, crew[i].bone[10], .058 * s, .058 * s), .07);
    var w = array<vec2f, 8>(vec2f(.036, .030), vec2f(.029, .021), vec2f(.036, .030), vec2f(.029, .021), vec2f(.056, .042), vec2f(.040, .026), vec2f(.056, .042), vec2f(.040, .026));
    for (var j = 0; j < 8; j++) { d = melt(d, stick(p, crew[i].bone[j + 2], w[j].x * s, w[j].y * s), .025); }
    // Flared trousers for some, then feet.
    if (i % 2u == 0u) { for (var j = 0; j < 2; j++) { let b = crew[i].bone[7 + 2 * j]; d = melt(d, stick(p, vec4f(mix(b.xy, b.zw, .45), b.zw), .026 * s, .056 * s), .02); } }
    for (var j = 0; j < 2; j++) {
        let f = crew[i].bone[7 + 2 * j].zw; let o = select(-1., 1., j == 1);
        d = melt(d, stick(p, vec4f(f, f + vec2f(.050 * o, -.012) * s), .026 * s, .019 * s), .02);
    }
    let q = (p - crew[i].head.xy) * vec2f(1.16, 1.);
    d = melt(d, length(q) - crew[i].head.z, .035);
    // An afro, a bun, a hat.
    let o = p - crew[i].head.xy;
    if (i == 1u) { d = melt(d, length(o - vec2f(0., .028) * s) - .118 * s - .006 * sin(atan2(o.y, o.x) * 17.) * s, .02); }
    if (i == 3u) { d = melt(d, length(o - vec2f(.02, .105) * s) - .040 * s, .02); }
    if (i == 4u || i == 0u) { d = melt(d, min(stick(o, vec4f(-.115, .040, .115, .040) * s, .010 * s, .010 * s), stick(o, vec4f(-.035, .085, .035, .085) * s, .040 * s, .040 * s)), .012); }
    return d;
}
// Light of all the figures: the tube, and a little inside it.
fn people(p: vec2f) -> vec3f {
    var c = vec3f(0.);
    for (var i = 0u; i < 5u; i++) {
        let d = body(p, i);
        if (d > .25) { continue; }
        let tube = smoothstep(.0125, .004, abs(d));
        let hot = smoothstep(.005, .0, abs(d));
        let tint = crew[i].tint;
        c = c * smoothstep(-.012, .004, d) + (tint.rgb * tube * 1.7 + (tint.rgb * .4 + .5) * hot * 1.1) * tint.w + tint.rgb * .13 * exp(d * 38.) * tint.w * step(d, 0.);
    }
    return c;
}
@compute @workgroup_size(8, 8) fn flow(@builtin(global_invocation_id) id: vec3u) {
    let size = vec2f(1280., 720.);
    let uv = (vec2f(id.xy) + .5) / size;
    let p = (uv * 2. - 1.) * vec2f(size.x / size.y, -1.);
    let dt = clamp(frame.motion.x, 0., .04);
    // The old light spreads out from the middle and up, and changes its color.
    let grow = dt * (.34 + .5 * now() + .7 * pulse());
    let b = (p - vec2f(0., -.25)) * (1. - grow) + vec2f(0., -.25);
    let wind = vec2f(noise(p * 3. + frame.time * .4) - .5, noise(p * 3. + 40. - frame.time * .3) - .5) * dt * .05;
    let from_ = (b + wind) * vec2f(size.y / size.x, -1.) * .5 + .5;
    var c = textureSampleLevel(trail, linear, from_, 0.).rgb;
    c = max(c * exp(-dt * 1.35) - dt * .015, vec3f(0.));
    // Each beat leaves the move that it ends hanging in the air.
    if (stamp()) { c = max(c, people(p) * .60); }
    textureStore(trail_next, vec2i(id.xy), vec4f(c * step(FLOOR - .03, p.y), 1.));
}
@fragment fn draw(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let p = place(at.xy);
    var c = vec3f(0.);
    let shine = p.y < FLOOR;
    var q = p;
    var dim = 1.;
    if (shine) {
        // A wet floor: the same picture upside down.
        let deep = FLOOR - p.y;
        q = vec2f(p.x + (noise(vec2f(p.x * 6., p.y * 60. + frame.time)) - .5) * .05 * smoothstep(0., .2, deep), FLOOR + deep * 2.2);
        dim = .42 * smoothstep(.24, .0, deep);
    }
    let old = textureSampleLevel(trail, linear, q * vec2f(frame.size.y / frame.size.x, -1.) * .5 + .5, 0.).rgb;
    if (!shine) {
        // The figures cover the light behind them.
        var cover = 1.;
        for (var i = 0u; i < 5u; i++) { cover = min(cover, smoothstep(-.01, .012, body(p, i))); }
        c = old * .60 * mix(.05, 1., cover) + people(p);
    } else { c = old * .5 + people(q); }
    // The line of the floor, with the spectrum in it.
    let l = level(abs(p.x) / 1.7);
    let f = abs(p.y - FLOOR);
    c = c * dim + ink(abs(p.x) / 1.7) * (smoothstep(.007, .002, f) * (.4 + 1.4 * l) + .30 * l * exp(-f * 22.)) * smoothstep(1.78, 1.2, abs(p.x));
    return vec4f(c, 1.);
}
