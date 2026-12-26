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


// A deck by the sea on Ibiza, ready for the party. The place is three pictures: warm lamps on, all lamps off,
// and only the white accent lamps, which get their colors here. Sun, sea, pools, beams and petals are computed.
@group(1) @binding(10) var lit: texture_2d<f32>;
@group(1) @binding(11) var dark: texture_2d<f32>;
@group(1) @binding(12) var accent: texture_2d<f32>;
@group(1) @binding(13) var parts: texture_2d<f32>; // open air, deck, kind: 1 sky, 2 sea and beach, 3 near, 4 pool
@group(1) @binding(14) var bulbs: texture_2d<f32>; // number of the bulb, its string, pool
const PIC = vec2f(1672., 941.);
const SUN = vec2f(827., 495.);
const GOLD = vec3f(1., .40, .06);
const PINK = vec3f(1., .02, .40);
const SEA = vec3f(0., .62, .66);
const VIOLET = vec3f(.34, .03, 1.);
const CORAL = vec3f(1., .13, .05);
const BLUE = vec3f(.01, .22, 1.);
fn linear_of(c: vec3f) -> vec3f { return c * (c * (c * .305306 + .682171) + .012523); }
fn pic(t: texture_2d<f32>, q: vec2f) -> vec3f { return linear_of(textureSampleLevel(t, linear, q / PIC, 0.).rgb); }
fn hit(d: f32, fall: f32) -> f32 { return smoothstep(-.25, .25, d) * exp(-max(d, 0.) * fall); }

// How far the new colors have come; it has its own clock, so that the next beat does not cut it short.
fn change() -> f32 { return smoothstep(0., .9, state(29u)); }
// Two party colors at a time: one for the arches, one for the palms. Other two every sixteen beats.
fn duo_of(k: u32, second: bool) -> vec3f {
    var a = array<vec3f, 8>(PINK, SEA, VIOLET, CORAL, BLUE, PINK, SEA, VIOLET);
    return a[(k % 4u) * 2u + select(0u, 1u, second)];
}
fn duo(second: bool) -> vec3f { let k = beats() / 16u; return mix(duo_of(k + 3u, second), duo_of(k, second), change()); }
// The pools stay sea green, and go to blue or violet for a while. Never through grey.
fn pool_color(near: f32) -> vec3f {
    let k = (beats() / 16u) % 4u;
    var a = array<vec3f, 4>(SEA, vec3f(.02, .30, 1.), SEA, vec3f(.26, .10, 1.));
    let c = mix(a[(k + 3u) % 4u], a[k], change());
    return mix(c, vec3f(0., .50, .85), .30 + .25 * sin(trip() * .25 - near * 2.5));
}
// The palms move in the wind, more at the ends of the leaves.
fn wind(q: vec2f) -> vec2f {
    var tree = array<vec4f, 3>(vec4f(253., 140., 250., 1.), vec4f(439., 308., 160., .7), vec4f(533., 380., 105., .5));
    var move_ = vec2f(0.);
    if (q.y > 440.) { return q; }
    let side = select(-1., 1., q.x > 833.);
    let p = vec2f(833. - abs(q.x - 833.), q.y);
    for (var i = 0; i < 3; i++) {
        let o = (p - tree[i].xy) / tree[i].z;
        let r = length(o * vec2f(1., 1.25));
        let far = smoothstep(.12, .6, r) * smoothstep(1.15, .8, r) * smoothstep(.45, .05, o.y);
        let t = frame.time * (.75 + .14 * f32(i)) + side * 1.7 + f32(i) * 2.;
        move_ += far * tree[i].w * vec2f(2.6 * sin(t + o.y * 3.) + 1.4 * sin(t * 2.3 + o.x * 7.), 2.4 * sin(t * 1.3 + o.x * 4.) + 1.1 * sin(t * 3.1 + o.x * 11.));
    }
    return q + move_;
}
fn sun_rgb() -> vec3f { return mix(vec3f(1., .33, .03), vec3f(1., .20, .06), now()); }
fn sky(q: vec2f) -> vec3f {
    let t = frame.time;
    var c = pic(lit, q);
    // The clouds drift through the light; the higher sky goes violet when the song is full.
    let cloud = fbm(vec2f(q.x * .0045 - t * .018, q.y * .020 + t * .004));
    let up = smoothstep(480., 330., q.y);
    c *= .55 + .85 * smoothstep(.25, .75, cloud);
    c *= mix(vec3f(1.), vec3f(.95, .75, 4.5), up * (.45 + .55 * now()));
    c += vec3f(.17, .006, .16) * exp(-pow((q.y - 370.) / 72., 2.)) * smoothstep(.3, .75, cloud) * (.25 + .75 * now()) * smoothstep(560., 180., abs(q.x - 827.));
    let o = q - SUN;
    let r = length(o);
    let a = atan2(o.x, -o.y);
    let rays = .6 + .8 * noise(vec2f(a * 7. + t * .06, t * .10)) * smoothstep(20., 90., r);
    c += sun_rgb() * (.42 * exp(-r / 34.) + .15 * exp(-r / 130.) * rays) * (.35 + .85 * bass() + .25 * pulse());
    c += vec3f(1., .62, .16) * smoothstep(20.5, 18.5, r) * (.30 + .75 * bass());
    if (q.y < 300.) {
        let id = floor(q / 13.); let h = hash(id);
        let p = (id + .2 + .6 * vec2f(hash(id + 4.), hash(id + 9.))) * 13.;
        c += vec3f(.8, .85, 1.) * step(.90, h) * exp(-dot(q - p, q - p) * 1.6) * (.30 + .28 * sin(t * (1. + 2. * hash(id + 2.)) + h * 90.)) * smoothstep(300., 160., q.y);
    }
    return c;
}
fn sea(q: vec2f) -> vec3f {
    let t = frame.time;
    let on = pic(lit, q);
    let deep = max(q.y - 495., 0.);
    let z = 60. / (deep + 5.); // far waves are small and close together
    let w1 = noise(vec2f((q.x - 827.) * .05 * z + t * .3, z * 9. + t * 1.1));
    let w2 = noise(vec2f((q.x - 827.) * .14 * z - t * .5, z * 21. + t * 1.9));
    let wet = smoothstep(47., 36., deep);
    var c = on * mix(1., .45 + 1.1 * w1, wet) * mix(vec3f(1.), vec3f(.9, .7, 1.9), .6 * now());
    // The road of the sun, broken by the waves.
    let x = (q.x - SUN.x) / (17. + deep * .75 + 16. * bass());
    let shine = smoothstep(.50, .80, w1 * .55 + w2 * .55 + .12 * exp(-x * x));
    c += mix(sun_rgb(), vec3f(1., .55, .16), .4) * exp(-x * x) * shine * wet * (.35 + 1.2 * bass() + .3 * pulse());
    c += (duo(false) + duo(true)) * .05 * shine * wet * now() * smoothstep(60., 220., abs(q.x - SUN.x));
    // A small wave runs up the beach and back.
    for (var i = 0; i < 2; i++) {
        let f = fract(t * .11 + f32(i) * .5);
        let line = 24. + 23. * sin(f * PI * .5) + 2.2 * noise(vec2f(q.x * .018, t * .15 + f32(i) * 9.));
        let d = deep - line;
        c += vec3f(1., .55, .38) * exp(-d * d * select(.12, 1.1, d > 0.)) * (.4 + .6 * noise(vec2f(q.x * .09, t * .6))) * .17 * sin(f * PI);
    }
    return c;
}
fn pool(q: vec2f) -> vec3f {
    let t = frame.time;
    let z = 300. / max(q.y - 495., 60.);
    let at = vec2f((q.x - 833.) / 300. * z, z * 2.2);
    let n = vec2f(noise(at * 9. + vec2f(t * .8, -t * .5)), noise(at * 9. + vec2f(5. - t * .6, t * .7))) - .5;
    let look = q + n * vec2f(20., 7.) / z;
    // Never over the edge of the pool.
    let ok = textureSampleLevel(bulbs, linear, look / PIC, 0.).b;
    let there = mix(q, look, smoothstep(.6, 1., ok));
    let deep = pic(accent, there);
    let mirror = max(pic(lit, there) - pic(dark, there) * .4, vec3f(0.));
    let s = since();
    // On the beat a wave of light runs from the sea to us.
    let near = (2.45 - z) / 1.5;
    let run = exp(-pow((near - s * 1.9) / .16, 2.)) * exp(-s * .7);
    let lamp = .34 + .40 * now() + .45 * level(.08 + .5 * near) + .9 * run * (.3 + .7 * now());
    let net = pow(noise(at * 7. + n * 1.6 + vec2f(t * .5, t * .3)) * noise(at * 7.7 - n * 1.6 - vec2f(t * .4, -t * .35) + 7.), .8);
    let edge = 1. - abs(noise(at * 5. + n * 2. + t * .25) * 2. - 1.);
    let edge2 = 1. - abs(noise(at * 6.3 - n * 2. - t * .22 + 11.) * 2. - 1.);
    let web = pow(edge * edge2, 5.) * 1.6 + net * .5;
    let tint = mix(pool_color(near), vec3f(.55, 1., 1.), .06);
    var c = tint * dot(deep, vec3f(.33)) * lamp * (.62 + 1.5 * web);
    c += tint * .05 * lamp * (.5 + web);
    c += mirror * (.55 + .5 * now());
    c += vec3f(1., .9, .8) * pow(noise(at * vec2f(16., 26.) + vec2f(t * 1.4, t)), 14.) * .8 * lamp;
    return c;
}
fn rings(q: vec2f) -> vec4f { // the loudspeakers; a covers
    let p = vec2f(830. - abs(q.x - 830.), q.y);
    if (abs(p.x - 632.7) > 16. || q.y < 462. || q.y > 540.) { return vec4f(0.); }
    var c = vec3f(0.);
    for (var i = 0; i < 3; i++) {
        let f = f32(i);
        let r = length(p - vec2f(632.7, 477. + f * 22.7 + select(0., .5, i == 2)));
        let l = level(.75 - f * .37);
        let color = mix(duo(i == 1), vec3f(1.), .12);
        c += color * smoothstep(1.7, .4, abs(r - (8.0 + 1.2 * f))) * (.35 + 1.5 * l);
        c += color * exp(-r * r / 14.) * l * .5 + color * smoothstep(8., 2., r) * .08 * l;
    }
    return vec4f(c, 1.);
}
fn beams(q: vec2f) -> vec3f {
    var from_ = array<vec2f, 4>(vec2f(596.7, 574.), vec2f(636.7, 579.), vec2f(1030.7, 579.), vec2f(1070., 575.));
    let k = (beats() / 16u) % 4u;
    let s = since();
    let b = beats();
    let snap = smoothstep(0., .30, s);
    let full = smoothstep(.45, .75, now());
    var c = vec3f(0.);
    for (var i = 0; i < 4; i++) {
        let side = select(1., -1., i < 2);
        let inner = i == 1 || i == 2;
        let f = select(0., 1., inner);
        let o = q - from_[i];
        if (o.y > 0.) { continue; }
        var a = 0.;
        if (k == 0u) { a = side * (.42 - .22 * f + .26 * sin(trip() * .34 + f * 1.2)); }
        else if (k == 1u) { let odd = (b + u32(f)) % 2u == 0u; a = side * mix(select(.60, -.28, odd), select(-.28, .60, odd), snap); }
        else if (k == 2u) { a = .60 * sin(trip() * .40 + f32(i) * .8); }
        else { a = side * (-.30 + .16 * f + .10 * sin(trip() * .5)); }
        let r = max(length(o), 1.);
        let angle = atan2(o.x, -o.y) - a;
        let color = mix(duo(inner), vec3f(1.), .04);
        let v = (.38 + .75 * level(.06 + .28 * f) + .25 * pulse());
        // One round beam, which opens into a fan of five when the song is full.
        let w = .042 + 3. / r;
        var body = (.40 * exp(-pow(angle / w, 2.) * 1.3) + .5 * exp(-pow(angle / w, 2.) * 7.)) * (1. - .55 * full);
        let step_ = .105;
        let n = clamp(round(angle / step_), -2., 2.);
        let thin = .011 + 1.6 / r;
        body += full * .75 * exp(-pow((angle - n * step_) / thin, 2.));
        c += color * body * v * exp(-r / 330.) * smoothstep(0., 16., r);
        c += (color + .3) * exp(-dot(o, o) / 50.) * v * 1.7;
    }
    let smoke = .18 + 1.15 * fbm(q * vec2f(.006, .008) + vec2f(frame.time * .06, frame.time * .05));
    return c * smoke * mix(.35, 1.05, now());
}
fn spots(q: vec2f) -> vec3f { // colored spots walk over the deck
    let z = 330. / max(q.y - 495., 40.);
    let p = vec2f((q.x - 833.) / 420. * z, z);
    var c = vec3f(0.);
    for (var i = 0; i < 5; i++) {
        let f = f32(i);
        let at = vec2f(.95 * sin(trip() * .31 + f * 1.9), 1.45 + .72 * cos(trip() * .25 + f * 2.6));
        c += duo(i % 2 == 0) * smoothstep(1., .30, length((p - at) * vec2f(1., .85)) / .32) * (.35 + .75 * level(f * .16));
    }
    return c * (.35 + .75 * now());
}
fn petals(q: vec2f) -> vec4f { // of the bougainvillea, in the wind from the sea
    let t = frame.time;
    var c = vec4f(0.);
    for (var i = 0; i < 4; i++) {
        let f = f32(i);
        let size = 92. + 58. * f;
        var p = q + vec2f(26. * sin(t * .45 + f * 2. + q.y * .007) + t * (9. + 5. * f), -t * (20. + 15. * f));
        p.x += f * 131.;
        let id = floor(p / size);
        let h = hash(id + f * 19.); let g = hash(id + f * 19. + 5.5);
        if (h > .05 + .20 * now()) { continue; }
        let o = p - (id + .28 + .44 * vec2f(g, hash(id + 2.2))) * size;
        let w = turn(o, g * 40. + t * (.4 + g) * select(-1., 1., g > .5));
        let flip = cos(t * (1.2 + 5. * h) + g * 50.);
        let half_ = vec2f(3.8 + 2.1 * f, (2.5 + 1.4 * f) * max(abs(flip), .18));
        // A leaf with a point at one end.
        let e = length(vec2f(w.x, w.y * (1. + .5 * smoothstep(0., 1., w.x / half_.x))) / half_) - 1.;
        let m = smoothstep(.22, -.12, e);
        let vein = 1. - .35 * exp(-w.y * w.y * 3.);
        let color = mix(vec3f(.75, .02, .28), vec3f(1., .16, .42), g) * vein * (.30 + .45 * abs(flip)) * (.45 + .55 * now() + .25 * pulse());
        c = vec4f(mix(c.rgb, color, m), max(c.a, m));
    }
    return c;
}
// How strong the accent lamps are: 0 the farthest arch, 1 the nearest.
fn accents(depth: f32, palm: f32) -> f32 {
    let k = (beats() / 16u) % 3u;
    let s = since();
    let calm = .30 + .30 * now();
    if (k == 0u) { return calm + .95 * level(mix(.62, .04, depth)); }
    if (k == 1u) { return calm + 1.05 * hit(s * 2.6 - depth, 1.5) * (.35 + .65 * now()); }
    let mine = (beats() + u32(palm > .5)) % 2u == 0u;
    return calm + select(.12 * now(), 1.0 * smoothstep(0., .08, s) * exp(-s * 1.2) * (.4 + .6 * now()), mine);
}
fn near_things(q: vec2f) -> vec3f {
    let on = pic(lit, q);
    let off = pic(dark, q);
    let white = pic(accent, q);
    let more = max(on - off * .3, vec3f(0.));
    let at = vec2i(clamp(q, vec2f(0.), PIC - 1.));
    let bulb = textureLoad(bulbs, at, 0).rg * 255.;
    let x = abs(q.x - 833.);
    let t = frame.time;
    let s = since();
    let b = beats();
    var v = .30 + .36 * now() + .20 * pulse();
    if (bulb.y > 40.) {
        // Bulbs: notes, a chase, or every other one.
        let n = floor(bulb.x / 4. + .5);
        let row = floor(bulb.y / 80. + .5);
        let k = (b / 16u) % 3u;
        if (k == 1u) { v = .30 + 1.15 * level(clamp(x / 520., 0., 1.) * .85); }
        else if (k == 2u) { v = .25 + 1.2 * pow(.5 + .5 * cos((n / 5. - trip() * select(-.9, .9, row == 2.)) * TAU), 2.); }
        else { v = .30 + 1.1 * select(0., exp(-s * 1.5), (u32(n + row) + b) % 2u == 0u) + .15 * pulse(); }
        v *= .55 + .6 * now();
    } else if (x < 101. && q.y > 555. && q.y < 612.) {
        // The front of the desk shows the spectrum.
        let h = (611. - q.y) / 54.;
        let l = level(x / 101. * .9);
        v = .22 + 1.25 * smoothstep(.16, -.12, h - l) + .15 * pulse();
    } else if (q.y > 520.) {
        // Candles and lanterns.
        v = .46 + .34 * now() + .16 * pulse() + .26 * (noise(vec2f(t * 5., floor(q.x / 46.) * 7.)) - .5);
    }
    let depth = smoothstep(290., 720., x);
    var tree = array<vec3f, 3>(vec3f(580., 120., 250.), vec3f(394., 280., 150.), vec3f(300., 365., 100.));
    var palm = 0.;
    for (var i = 0; i < 3; i++) { palm = max(palm, smoothstep(1.05, .7, length((vec2f(x, q.y) - tree[i].xy) / tree[i].z * vec2f(1., 1.35)))); }
    palm *= smoothstep(725., 660., x + max(q.y - 60., 0.) * .55) * smoothstep(.0, .02, off.g + .02 - off.r * .5);
    // The white light takes the color of the lamp and of the thing it falls on.
    let own = off / max(max(off.r, max(off.g, off.b)), .004);
    let color = mix(duo(false), duo(true), palm);
    // Flowers keep their own pink under every lamp.
    let flower = smoothstep(.25, .6, (own.r - own.g) * smoothstep(.002, .010, off.r)) * (1. - palm);
    var c = white * mix(vec3f(1.), own, .45 + .5 * flower) * mix(color * 1.25 + .03, color * .45 + vec3f(1., .10, .55), flower) * accents(depth, palm) * 1.35;
    let wash = off * (vec3f(.10, .10, .14) + (duo(false) + duo(true)) * .45 * exp(-x / 420.) * smoothstep(380., 600., q.y) * (.3 + .7 * now() + .5 * pulse()));
    let dim = mix(1., .72, smoothstep(.03, .3, white.r) * now() * step(bulb.y, 40.));
    c += wash + more * v * 1.1 * dim;
    let r = rings(q);
    return mix(c, c * .35 + r.rgb, r.a);
}
@fragment fn draw(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let q0 = at.xy / frame.size * PIC;
    let q = wind(q0);
    let t = frame.time;
    let what = textureSampleLevel(parts, linear, q / PIC, 0.);
    let water = textureSampleLevel(bulbs, linear, q / PIC, 0.).b;
    var c = vec3f(0.);
    if (what.g > .5) {
        // Oiled wood: the warm lights as they are, the colored ones and the beams upside down in it.
        let on = pic(lit, q);
        let off = pic(dark, q);
        let deep = q.y - 612.;
        let row = noise(vec2f(q.x * .012, q.y * .35 / (1. + deep * .010))) - .5;
        let fine = noise(vec2f(q.x * .05, q.y * .9 / (1. + deep * .010)) + 9.) - .5;
        let grain = .45 + 9. * dot(off, vec3f(.33));
        let x = abs(q.x - 833.);
        let gloss = grain * smoothstep(-4., 26., deep);
        let middle = exp(-pow((q.x - 830.) / 110., 2.));
        c = off * .12 + max(on - off * .3, vec3f(0.)) * mix(.20 + .30 * now() + .18 * pulse(), .16 + .75 * bass(), middle);
        c += pic(accent, q) * mix(duo(true), duo(false), smoothstep(150., 480., x)) * (.5 + .9 * now()) * 1.2;
        let look = vec2f(q.x + (row + .5 * fine) * (4. + deep * .05), 560. - deep * .95 + fine * (12. + deep * .2));
        c += beams(look) * gloss * .26 * exp(-deep / 300.);
        c += off * spots(q) * 6. + spots(q) * gloss * .035;
        // Long streaks under the four lamps.
        for (var i = 0; i < 2; i++) {
            let r = x - select(236., 197., i == 1) + (row + fine) * 9.;
            c += duo(i == 1) * exp(-r * r / (90. + deep * 1.5)) * exp(-deep / 230.) * gloss * (.16 + .30 * now() + .34 * pulse()) * .8;
        }
        // The pools throw their light on the boards beside them.
        let rim = 270. + (q.y - 620.) * 1.93;
        c += off * pool_color(1.) * 5. * exp(-max(rim - x, 0.) / 55.) * (.3 + .7 * now()) * smoothstep(820., 760., q.y);
    } else {
        let kind = u32(textureLoad(parts, vec2i(clamp(q, vec2f(0.), PIC - 1.)), 0).b * 255. / 40. + .5);
        c = near_things(q);
        if (what.r > .01) {
            var far = vec3f(0.);
            if (q.y > 495.) { far = sea(q); } else { far = sky(q); }
            far += pic(accent, q) * duo(true) * accents(.3, 1.) * 1.7 * step(q.y, 440.);
            // Thin smoke behind the desk takes the colors of the lamps.
            let m = fbm(vec2f(q.x * .008 + t * .05, q.y * .02 - t * .06));
            far += (duo(false) * smoothstep(1000., 700., q.x) + duo(true) * smoothstep(660., 960., q.x)) * smoothstep(.35, .8, m) * exp(-abs(q.y - 560.) / 40.) * (.03 + .12 * now()) * smoothstep(420., 300., abs(q.x - 833.));
            c = mix(c, far, what.r);
        }
        if (water > .01) { c = mix(c, pool(q), water); }
        if (kind != 4u) { c += beams(q0); }
    }
    let p = petals(q0);
    c = mix(c, p.rgb, p.a);
    return vec4f(c * 1.1, 1.);
}
