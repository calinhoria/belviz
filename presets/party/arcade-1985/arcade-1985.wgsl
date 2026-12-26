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

// A neon night in 1985. The hall is two pictures, all tubes on and all off; every palm, cabinet and screen is switched
// between them. The sunset, the grid that rushes at us, the flying triangles and the games are computed.
@group(1) @binding(10) var lit: texture_2d<f32>;
@group(1) @binding(11) var dark: texture_2d<f32>;
@group(1) @binding(12) var screens: texture_2d<f32>; // place on a screen, and which one
@group(1) @binding(13) var parts: texture_2d<f32>; // sky, floor, and which palm or cabinet
const PIC = vec2f(1672., 941.);
const EYE = vec2f(835.5, 598.);
const PINK = vec3f(1., .012, .36);
const CYAN = vec3f(.0, .60, 1.);
const SUN = vec2f(835.5, 562.);
fn linear_of(c: vec3f) -> vec3f { return c * (c * (c * .305306 + .682171) + .012523); }
fn pic(t: texture_2d<f32>, q: vec2f) -> vec3f { return linear_of(textureSampleLevel(t, linear, q / PIC, 0.).rgb); }
// --- the sunset: its slices are the spectrum, low notes at the horizon ---
fn sunset(q: vec2f) -> vec3f {
    let t = frame.time;
    let h = clamp((600. - q.y) / 215., 0., 1.);
    var c = mix(vec3f(.62, .03, .30), vec3f(.045, .008, .16), smoothstep(0., .55, h)) * (.40 + .35 * now() + .25 * bass());
    c = mix(c, vec3f(.010, .003, .045), smoothstep(.45, 1., h));
    let g = floor(q / 5.); let s = hash(g + 9.);
    c += vec3f(.8, .8, 1.) * step(.975, s) * smoothstep(2.4, .4, length(fract(q / 5.) * 5. - 2.5)) * h * (.55 + .45 * sin(t * (1. + 3. * s) + s * 900.)) * 1.2;
    let o = q - SUN;
    let r = 134. * (1. + .035 * pulse() + .05 * bass());
    let y = -o.y / r; // 0 at the horizon of the sun, 1 at its top
    let n = 11.;
    let row = floor(clamp(y + .25, 0., 1.249) / 1.25 * n);
    let mid = (row + .5) / n * 1.25 - .25;
    let l = level((row - 1.) / 9.);
    let half = sqrt(max(1. - mid * mid, 0.)) * r;
    let long = mix(sqrt(max(1. - y * y, 0.)) * r, half * (.62 + .85 * l), .72);
    let in_row = fract(clamp(y + .25, 0., 1.249) / 1.25 * n);
    let gap = mix(.46, .06, smoothstep(0., .85, y + .1));
    let on = smoothstep(1.5, -1.5, abs(o.x) - long) * smoothstep(gap - .04, gap + .04, in_row) * step(y, 1.) * step(-.25, y);
    let color = mix(vec3f(1., .015, .28), vec3f(1., .55, .03), smoothstep(-.05, .85, y)) * (1.05 + .5 * l + .35 * pulse());
    c = mix(c, color, on);
    return c + vec3f(1., .12, .22) * exp(-max(length(o) - r, 0.) * .022) * (.12 + .28 * bass()) * (1. - on);
}
// --- the games on the screens ---
fn game(u: vec2f, id: u32) -> vec3f {
    let t = frame.time;
    let b = beats();
    let k = (id * 5u + b / 16u) % 4u;
    let size = vec2f(22., 18.);
    let g = floor(u * size);
    let e = abs(fract(u * size) - .5);
    let dot_ = smoothstep(.50, .38, max(e.x, e.y));
    var c = vec3f(.0, .012, .035);
    if (k == 0u) {
        // Bars.
        let l = level(floor(g.x / 2.) / 10.);
        let y = 1. - (g.y + .5) / size.y;
        c += mix(CYAN, PINK, smoothstep(.15, .85, y)) * step(y, l) * step(.5, (g.x % 2.) + .6) * 1.4;
    } else if (k == 1u) {
        // Rows of small monsters step to the beat.
        let step_ = f32(b % 8u); let x = g.x + abs(step_ - 4.) - 2.;
        let cell = vec2f(floor(x / 7.), floor((g.y - 1.) / 6.)); let m = vec2f(x - cell.x * 7., g.y - 1. - cell.y * 6.);
        let a = vec2f(abs(m.x - 2.5), m.y);
var rows = array<u32, 5>(2u, 7u, 5u, 7u, select(2u, 4u, b % 2u == 0u));
        let inside = m.x < 5.5 && m.y < 4.5 && cell.y > -.5 && cell.y < 1.5;
        let on = select(0., f32((rows[u32(clamp(m.y, 0., 4.))] >> u32(clamp(a.x, 0., 2.))) & 1u), inside);
        c += select(vec3f(.15, 1., .12), vec3f(1., .55, .02), cell.y > .5) * on * 1.3;
        c += vec3f(1.) * step(abs(g.x - floor(11. + 8. * sin(t * 1.3))), 1.2) * step(16.5, g.y);
        c += PINK * step(abs(g.x - floor(11. + 8. * sin((t - since()) * 1.3))), .4) * step(abs(g.y - floor(16. - since() * 40.)), 1.) * 2.;
    } else if (k == 2u) {
        // A road into the distance.
        let y = u.y - .38;
        if (y > 0.) {
            let z = .16 / (y + .015); let x = (u.x - .5) / (y + .02) + .8 * sin(trip() * .4 + z * .5) * z * .10;
            c += select(vec3f(.02, .22, .06), vec3f(.05, .05, .08), abs(x) < .72) * (.6 + .5 * step(.5, fract(z * 2. + trip() * 3.)));
            c += vec3f(1., .9, .5) * step(abs(x), .05) * step(.5, fract(z * 2. + trip() * 3.)) + PINK * step(abs(abs(x) - .72), .07) * 1.3;
        } else { c = mix(vec3f(.25, .01, .30), vec3f(1., .20, .05), u.y / .38) * .7 + vec3f(1., .7, .1) * step(length((u - vec2f(.5, .36)) * vec2f(1.2, 1.)), .15); }
    } else {
        // Rings that run out on every beat.
        let d = length((g + .5) / size - .5) * 2.4;
        let w = fract(d * 1.4 - trip() * .9);
        c += mix(PINK, CYAN, step(.5, fract(d * .7 - trip() * .45))) * step(.5, w) * (.3 + 1.0 * exp(-abs(d - since() * 3.) * 3.));
    }
    // Lines and curve of the tube.
    let q = u * 2. - 1.;
    return c * mix(.45, 1., dot_) * (1. - .35 * dot(q * q, q * q)) * 1.25;
}
// How bright each thing is.
fn palm(q: vec2f, k: u32, crown: bool) -> f32 {
    let f = f32(k);
    let mode = (beats() / 16u) % 3u;
    var v = 0.;
    if (crown) {
        let d = since() * 6. - (2. - f) * .8;
        v = .14 + 1.15 * select(level(.75 - .3 * f), smoothstep(-.1, .2, d) * exp(-max(d, 0.) * .8), mode == 1u);
        if (mode == 2u) { v = .12 + 1.2 * select(0., 1., (beats() + k + select(0u, 1u, q.x > 835.)) % 2u == 0u) * exp(-since() * 1.6); }
    } else {
        // The rings of the trunk fill up from the ground.
        var top = array<f32, 3>(190., 372., 462.); var low = array<f32, 3>(735., 595., 598.);
        let h = (low[k] - q.y) / (low[k] - top[k]);
        v = .07 + 1.25 * smoothstep(.02, -.02, h - level(.04 + .10 * f) * 1.05);
    }
    return v;
}
fn neon(d: f32, w: f32) -> vec2f { return vec2f(smoothstep(w, w * .35, abs(d)), exp(-abs(d) / w * .42)); }
fn triangle(p: vec2f, w: f32) -> f32 { // points down, top edge at 0, as wide as 2 w
    let q = vec2f(abs(p.x), p.y);
    let n = normalize(vec2f(.755, 1.));
    return max(-q.y, dot(q - vec2f(w, 0.), n));
}
fn hall(q: vec2f) -> vec3f {
    let on = pic(lit, q);
    let off = pic(dark, q) * .55;
    let what = textureSampleLevel(parts, linear, q / PIC, 0.).rgb;
    let code = u32(textureLoad(parts, vec2i(clamp(q, vec2f(0.), PIC - 1.)), 0).b * 255. / 16. + .5);
    let more = max(on - off, vec3f(0.));
    var v = .25 + .45 * now() + .5 * pulse();
    if (code >= 1u && code <= 3u) { v = palm(q, code - 1u, more.b > more.r * 1.1); }
    else if (code >= 4u) {
        // Cabinets: outlines run towards us with the beat, orange signs play the notes.
        let k = f32(code - 4u);
        let d = since() * 14. - (5. - k);
        v = .30 + .30 * now() + .95 * smoothstep(-.3, .3, d) * exp(-max(d, 0.) * .35);
        if (more.g > more.b * 1.6) { v = .05 + 1.0 * level(.12 + .15 * k + select(0., .07, q.x > 835.)); }
    }
    var c = off + more * v * 1.2;
    let s = textureLoad(screens, vec2i(clamp(q, vec2f(0.), PIC - 1.)), 0).rgb;
    let id = u32(s.b * 255. / 16. + .5);
    if (id > 0u) { c = game(s.rg, id) * (.75 + .45 * now()) + on * .03; }
    return mix(c, sunset(q), what.r);
}
@fragment fn draw(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let q = at.xy / frame.size * PIC;
    let t = frame.time;
    let floor_ = textureSampleLevel(parts, linear, q / PIC, 0.).g;
    var c = vec3f(0.);
    if (floor_ < .995) { c = hall(q); }
    if (floor_ > .005) {
        let y = max(q.y - EYE.y, 1.);
        let z = 625. / y;
        let x = (q.x - EYE.x) / (1.05 * y);
        let deep = q.y - 629.;
        // Wet stone: what is painted, and the sunset broken up by ripples.
        let wet = pic(lit, q);
        let ripple = noise(vec2f(q.x * .05 / (1. + deep * .004), q.y * .55 / (1. + deep * .010))) - .5;
        let back = vec2f(q.x + ripple * (6. + deep * .16), 612. - deep * .70);
        var f = wet * (.45 + .45 * now() + .5 * pulse());
        f += sunset(back) * smoothstep(320., 20., deep) * smoothstep(330., 90., abs(q.x - EYE.x)) * (.30 + .55 * noise(vec2f(q.x * .03, q.y * .35))) * .80;
        // The grid rushes at us.
        let road = trip() * 1.5;
        let g = vec2f(x, z + road);
        let near = abs(fract(g + .5) - .5);
        let px = vec2f(1. / (1.05 * y), z / y) * PIC.y / frame.size.y;
        let w = max(vec2f(.012, .014), px * 1.0);
        let line = smoothstep(w * 1.7, w * .5, near) * min(vec2f(1.), vec2f(.012, .014) / w * 2.6 + .12);
        let halo = exp(-near / (w * 3.5 + .012));
        let d = (z - (16. - since() * 30.)) * .55;
        let wave_ = exp(-d * d) * exp(-since() * .8);
        let lines = max(line.x, line.y); let glow_ = max(halo.x, halo.y);
        let far = smoothstep(21., 9., z);
        f += (PINK * (lines * 1.5 + glow_ * .11) + vec3f(.35, .25, .30) * lines) * far * (.40 + .55 * now() + .55 * bass() + 1.4 * wave_);
        // Some tiles light up with a note of their own.
        let id = floor(g); let h = hash(id + 5.);
        let l = level(fract(h * 5.7));
        let e = max(near.x, near.y);
        f += mix(CYAN, PINK, step(.80, h)) * step(.70, h) * l * l * l * (.10 + .55 * smoothstep(.0, .1, .5 - e)) * smoothstep(12., 4., z) * step(abs(x), 4.2) * .9;
        c = mix(c, f, floor_);
    }
    // Low mist at the far end.
    let m = fbm(q * vec2f(.006, .02) + vec2f(t * .05, t * .02));
    c += mix(PINK, vec3f(.35, .06, 1.), .5) * exp(-abs(q.y - 632.) * .030) * smoothstep(.25, .8, m) * (.10 + .22 * bass()) * smoothstep(620., 200., abs(q.x - 835.));
    // Triangles fly out of the sunset and over our heads.
    for (var i = 0; i < 5; i++) {
        let f = fract(f32(i) / 5. + trip() * .085);
        let w = 34. * exp(3.35 * f);
        let o = q - vec2f(835.5, 512. - 1.66 * w);
        let seen = smoothstep(0., .12, f) * smoothstep(1., .84, f);
        let edge = 14. * (1.6 + w * .0125);
        let da = triangle(o, w);
        if (da > edge) { continue; }
        let calm = smoothstep(edge, edge * .4, da);
        let turnf = f32(i);
        let hit = select(.40, 1.35, (beats() + u32(i)) % 5u == 0u) * (.65 + .5 * now()) + .5 * pulse();
        let tube = 1.6 + w * .0125;
        let a = neon(da, tube) * vec2f(1., calm);
        let ring = neon(length(o - vec2f(0., w * .31)) - w * (.245 + .05 * level(.2 + .15 * turnf)), tube * .9) * vec2f(1., calm);
        c += (PINK * (a.x * 1.7 + a.y * .30) + a.x * a.x * .45) * seen * hit;
        c += (CYAN * (ring.x * 1.7 + ring.y * .28) + ring.x * ring.x * .40) * seen * hit;
    }
    return vec4f(c * 1.1, 1.);
}
