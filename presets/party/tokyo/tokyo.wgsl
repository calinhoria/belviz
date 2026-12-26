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


// The great crossing in Tokyo, ready for the party. The place is four pictures: warm lamps on, all lamps off,
// only the white lamps under the cherry trees, and only the screens in plain white. What the screens show is
// computed, and its colors go into the light on the houses and into the wet stone.
@group(1) @binding(10) var lit: texture_2d<f32>;
@group(1) @binding(11) var dark: texture_2d<f32>;
@group(1) @binding(12) var accent: texture_2d<f32>;
@group(1) @binding(13) var screens: texture_2d<f32>;
@group(1) @binding(14) var parts: texture_2d<f32>;  // blossoms, floor, screens
@group(1) @binding(15) var bulbs: texture_2d<f32>;  // number, what it is: 80 bulb, 160 lantern, 240 stripe; how far it swings
@group(1) @binding(16) var panels: texture_2d<f32>; // number of the screen, place on it
@group(1) @binding(17) var show: texture_2d<f32>;
const PIC = vec2f(1672., 941.);
const GOLD = vec3f(1., .40, .06);
const PINK = vec3f(1., .02, .42);
const CYAN = vec3f(0., .55, .85);
const RED = vec3f(1., .015, .03);
const VIOLET = vec3f(.32, .02, 1.);
const BLUE = vec3f(.01, .13, 1.);
fn linear_of(c: vec3f) -> vec3f { return c * (c * (c * .305306 + .682171) + .012523); }
fn pic(t: texture_2d<f32>, q: vec2f) -> vec3f { return linear_of(textureSampleLevel(t, linear, q / PIC, 0.).rgb); }
fn hit(d: f32, fall: f32) -> f32 { return smoothstep(-.25, .25, d) * exp(-max(d, 0.) * fall); }


// How far the new colors have come; it has its own clock, so that the next beat does not cut it short.
fn change() -> f32 { return smoothstep(0., .9, state(29u)); }
fn duo_of(k: u32, second: bool) -> vec3f { // two colors of the night at a time
    var a = array<vec3f, 8>(PINK, CYAN, RED, VIOLET, PINK, BLUE, VIOLET, CYAN);
    return a[(k % 4u) * 2u + select(0u, 1u, second)];
}
fn duo(second: bool) -> vec3f { let k = beats() / 16u; return mix(duo_of(k + 3u, second), duo_of(k, second), change()); }

// --- what the screens show. p: 0 to the width in x, 0 to 1 downwards ---
fn silk(p: vec2f, a: vec3f, b: vec3f) -> vec3f { // cloths of light
    let t = trip() * .16;
    var q = p * vec2f(.8, 1.);
    q += .30 * vec2f(sin(q.y * 2.6 + t * 1.3), cos(q.x * 2.1 - t));
    q += .16 * vec2f(sin(q.y * 5.1 - t * 1.9 + 2.), cos(q.x * 4.3 + t * 1.6));
    let v = q.y * 2.2 + q.x * 1.1 + t * .5;
    let fold = .5 + .5 * sin(v * 3.1);
    let line = pow(1. - abs(sin(v * 3.1 + .8 * sin(q.x * 3. + t))), 7.);
    var c = mix(a, b, smoothstep(.15, .85, .5 + .5 * sin(v * 1.35 + q.x))) * (.16 + .95 * fold * fold);
    c += mix(b, vec3f(1., .75, .95), .55) * line * (.25 + .9 * level(.45));
    return c * (.75 + .5 * bass());
}
fn scales(p: vec2f, a: vec3f, b: vec3f) -> vec3f { // the old pattern of waves: arcs over arcs
    let size = .21;
    var c = a * .03;
    let row0 = floor(p.y / (size * .5));
    for (var k = 1; k >= -1; k--) {
        let row = row0 + f32(k);
        let odd = abs(fract(row * .5)) * 2.;
        let x = p.x / size - odd * .5;
        let id = floor(x);
        let mid = vec2f((id + .5 + odd * .5) * size, (row + 1.) * size * .5);
        let r = length(p - mid) / (size * .5);
        if (r > 1. || p.y > mid.y) { continue; }
        let far = length(mid - vec2f(1., .6));
        let l = level(clamp(far * .55, 0., 1.)) + .7 * hit(since() * 2.4 - far, 2.2);
        let ring = smoothstep(.10, .03, abs(fract(r * 3.) - .5) - .16);
        c = mix(a, b, clamp(far * .7, 0., 1.)) * (.05 + ring * (.14 + 1.15 * l));
    }
    return c;
}
fn rising(p: vec2f, wide: f32, a: vec3f, b: vec3f) -> vec3f { // a red sun that breathes, behind bands of mist
    let o = p - vec2f(wide * .5, .54);
    let r = length(o);
    let big = .27 + .10 * bass();
    // Quiet rings go out from it, as on water.
    let ring = pow(.5 + .5 * cos((r * 4.5 - trip() * .22) * TAU), 5.) * smoothstep(1.3, .3, r);
    var c = mix(a, b, clamp(p.y, 0., 1.)) * (.16 + .55 * ring * (.25 + .9 * level(clamp(r * .8, 0., 1.))));
    c += RED * .8 * exp(-max(r - big, 0.) * 7.) * .6;
    c = mix(c, mix(vec3f(1., .10, .02), RED, clamp(o.y * 2. + .5, 0., 1.)) * 1.25, smoothstep(.012, -.012, r - big));
    let mist = smoothstep(.55, .8, noise(vec2f(p.x * 1.3 - trip() * .12, floor(p.y * 9.) * 3.7))) * smoothstep(.45, .30, abs(fract(p.y * 9.) - .5));
    return mix(c, b * .55 + .10, mist * .55);
}
fn columns(p: vec2f, wide: f32, a: vec3f, b: vec3f) -> vec3f { // the spectrum in blocks of light
    let n = floor(p.x * 14.);
    let x = abs((n + .5) / 14. - wide * .5) / (wide * .5);
    let l = level(x * .92);
    let y = abs(p.y - .5) * 2.;
    let cell = vec2f(fract(p.x * 14.), fract(y * 11.));
    let on = smoothstep(.03, -.03, (floor(y * 11.) + .5) / 11. - l * .95);
    let box = smoothstep(.06, .14, cell.x) * smoothstep(.94, .86, cell.x) * smoothstep(.08, .2, cell.y) * smoothstep(.95, .82, cell.y);
    return mix(a, b, y) * box * (.05 + 1.15 * on) + mix(a, b, y) * .06 * exp(-y * 2.);
}
fn drift(p: vec2f, wide: f32, a: vec3f, b: vec3f) -> vec3f { // the lights of a road at night, seen at speed
    let o = p - vec2f(wide * (.5 + .16 * sin(trip() * .13)), .46);
    let r = max(length(o), .02);
    let angle = atan2(o.y, o.x) / TAU * 46.;
    let id = floor(angle);
    let h = hash(vec2f(id, 3.));
    let z = .35 / r + trip() * (1.1 + 1.2 * h);
    let dash = smoothstep(.62, .92, noise(vec2f(z * .9 + h * 40., id)));
    let thin = smoothstep(.5, .1, abs(fract(angle) - .5));
    let l = level(h * .9);
    return mix(a, b, step(.5, hash(vec2f(id, 9.)))) * dash * thin * smoothstep(.03, .5, r) * (.5 + 1.7 * l) + mix(a, b, .5) * .30 * exp(-r * 5.) * (.4 + bass()) + b * .02;
}
fn program(k: u32, p: vec2f, wide: f32, a: vec3f, b: vec3f) -> vec3f {
    switch (k % 5u) {
        case 0u: { return silk(p, a, b); }
        case 1u: { return columns(p, wide, a, b); }
        case 2u: { return rising(p, wide, a, b); }
        case 3u: { return drift(p, wide, a, b); }
        default: { return scales(p, a, b); }
    }
}
fn sign(n: u32, u: vec2f, a: vec3f, b: vec3f) -> vec3f { // the narrow ones: calm colors that rise with their note
    let h = hash(vec2f(f32(n), 5.));
    let one = select(a, b, (n & 1u) == 0u); let two = select(b, a, (n & 1u) == 0u);
    let l = level(h * .85);
    let y = 1. - u.y;
    var c = mix(one, two, smoothstep(.2, .8, fract(y * .5 + trip() * .05 * (.5 + h) + h) * 2. - .5)) * (.26 + .22 * now());
    c += mix(one, vec3f(1.), .06) * .80 * smoothstep(.03, -.03, y - l);
    if (n % 3u == 0u) { // a ring that goes up
        let o = vec2f(u.x - .5, (y - fract(trip() * .07 + h) * 1.4 + .2) * 3.);
        c += (one + .15) * smoothstep(.10, .03, abs(length(o) - .30));
    }
    return c;
}
@fragment fn play(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let uv = at.xy / frame.size;
    let m = textureLoad(panels, vec2i(clamp(uv * PIC, vec2f(0.), PIC - 1.)), 0);
    let n = u32(m.r * 255. / 4. + .5);
    if (n == 0u) { return vec4f(0.); }
    let u = m.gb;
    let k = beats() / 16u;
    // The new program comes in from the side.
    let old = u.x * .8 > change() * 1.0 && change() < 1.;
    let j = select(k, k + 4u, old);
    let a = duo_of(select(k, k + 3u, old), false); let b = duo_of(select(k, k + 3u, old), true);
    var c = vec3f(0.);
    if (n == 1u) { c = program(j + 2u, u * vec2f(2.3, 1.), 2.3, a, b) * (.90 + .10 * smoothstep(.03, .08, abs(fract(u.x * 21.) - .5))) ; }
    else if (n == 2u) { c = program(j + 2u, u * vec2f(1.8, 1.), 1.8, a, b); }
    else if (n == 3u) { c = program(j, u * vec2f(2.1, 1.), 2.1, a, b); }
    else if (n == 4u) { c = columns(vec2f(u.x * 3.4, u.y * .5), 3.4, b, a) * 1.1; }
    else if (uv.y * PIC.y > 590.) { c = mix(a, b, .5 + .5 * sin(u.x * 9. - trip() * 1.2)) * (.35 + 1.5 * exp(-pow((abs(u.x - .5) * 2. - since() * 2.2) / .18, 2.)) * exp(-since()) + .7 * bass()); }
    else if (n == 6u) { c = silk(u * vec2f(1., 1.2) + 3., b, a); }
    else { c = sign(n, u, a, b); }
    // Glass between the pieces of the two large ones.
    if (n < 3u) { let s = fract(u.x * select(16., 26., n == 1u)); c *= 1. - .45 * (smoothstep(.05, .0, s) + smoothstep(.95, 1., s)); }
    return vec4f(c * (.55 + .50 * now() + .08 * pulse()), 1.);
}
// The mean color of the screens round a place.
fn seen(q: vec2f, across: f32, down: f32, soft: f32) -> vec4f {
    var c = vec4f(0.);
    for (var i = 0; i < 5; i++) { for (var j = -1; j <= 1; j++) {
        let p = q + vec2f(f32(j) * across, (f32(i) - 2.) * down);
        if (p.y < 0. || p.y > 605.) { continue; }
        c += textureSampleLevel(show, linear, p / PIC, 0.) * exp(-pow((f32(i) - 2.) / soft, 2.));
    } }
    return c;
}
fn air(x: f32) -> vec3f { // the color that lies in the street
    var c = vec3f(0.);
    for (var i = 0; i < 4; i++) {
        let f = (f32(i) + .5) / 4.;
        let l = textureSampleLevel(show, linear, vec2f(mix(285., 515., f), 150.) / PIC, 0.).rgb;
        let m = textureSampleLevel(show, linear, vec2f(mix(700., 965., f), 490.) / PIC, 0.).rgb;
        let r = textureSampleLevel(show, linear, vec2f(mix(1270., 1640., f), 165. - 40. * f) / PIC, 0.).rgb;
        c += l * smoothstep(900., 300., x) + m * (.25 + .75 * exp(-pow((x - 833.) / 330., 2.))) + r * smoothstep(760., 1350., x);
    }
    return c * .25 + (duo(false) + duo(true)) * .06;
}
fn wind(q: vec2f) -> vec2f {
    let leaf = textureSampleLevel(parts, linear, q / PIC, 0.).r * smoothstep(550., 430., q.y);
    let swing = textureSampleLevel(bulbs, linear, q / PIC, 0.).b;
    let t = frame.time;
    var o = leaf * vec2f(2.0 * sin(t * .8 + q.x * .012 + q.y * .015) + .9 * sin(t * 2.2 + q.x * .05), 1.3 * sin(t * 1.1 + q.x * .02) + .7 * sin(t * 2.7 + q.y * .06));
    o += swing * vec2f(2.4 * sin(t * 1.15 + q.x * .011), .8 * sin(t * 2.3 + q.x * .02));
    return q + o;
}
fn beams(q: vec2f) -> vec3f {
    var from_ = array<vec2f, 6>(vec2f(633., 422.), vec2f(681., 446.), vec2f(666., 541.), vec2f(1006., 541.), vec2f(986., 446.), vec2f(1039., 421.));
    let k = (beats() / 16u) % 4u;
    let s = since();
    let b = beats();
    let snap = smoothstep(0., .30, s);
    let full = smoothstep(.55, .85, now());
    var c = vec3f(0.);
    for (var i = 0; i < 6; i++) {
        let side = select(1., -1., i < 3);
        let n_ = select(i, 5 - i, i > 2);
        let f = f32(n_) * .5;
        let o = q - from_[i];
        if (o.y > 0.) { continue; }
        var a = 0.;
        if (k == 0u) { a = side * (.55 - .24 * f + .22 * sin(trip() * .34 + f * 1.2)); }
        else if (k == 1u) { let odd = (b + u32(n_)) % 2u == 0u; a = side * mix(select(.70, .10, odd), select(.10, .70, odd), snap); }
        else if (k == 2u) { a = .60 * sin(trip() * .40 + f32(i) * .8); }
        else { a = side * (.20 + .30 * f + .16 * sin(trip() * .5)); }
        let r = max(length(o), 1.);
        let angle = atan2(o.x, -o.y) - a;
        let color = mix(duo(n_ == 1), vec3f(1.), .04);
        let v = (.38 + .75 * level(.06 + .28 * f) + .25 * pulse());
        let w = .050 + 3. / r;
        var body = (.40 * exp(-pow(angle / w, 2.) * 1.3) + .5 * exp(-pow(angle / w, 2.) * 7.)) * (1. - .5 * full);
        let step_ = .12;
        let n = clamp(round(angle / step_), -1., 1.);
        body += full * .6 * exp(-pow((angle - n * step_) / (.014 + 1.6 / r), 2.));
        c += color * body * v * exp(-r / 250.) * smoothstep(0., 16., r);
        c += (color + .3) * exp(-dot(o, o) / 60.) * v * 1.7;
    }
    let mist = .18 + 1.15 * fbm(q * vec2f(.006, .008) + vec2f(frame.time * .06, frame.time * .05));
    return c * mist * mix(.35, 1.0, now());
}
fn spots(q: vec2f) -> vec3f { // colored spots walk over the deck
    let z = 330. / max(q.y - 470., 40.);
    let p = vec2f((q.x - 833.) / 420. * z, z);
    var c = vec3f(0.);
    for (var i = 0; i < 4; i++) {
        let f = f32(i);
        let at = vec2f(.95 * sin(trip() * .31 + f * 1.9), 1.45 + .72 * cos(trip() * .25 + f * 2.6));
        c += duo(i % 2 == 0) * smoothstep(1., .30, length((p - at) * vec2f(1., .85)) / .32) * (.35 + .75 * level(f * .16));
    }
    return c * (.35 + .75 * now());
}
fn petals(q: vec2f) -> vec4f { // of the cherry trees, in the wind between the houses
    let t = frame.time;
    var c = vec4f(0.);
    for (var i = 0; i < 4; i++) {
        let f = f32(i);
        let size = 92. + 58. * f;
        var p = q + vec2f(26. * sin(t * .45 + f * 2. + q.y * .007) + t * (9. + 5. * f), -t * (20. + 15. * f));
        p.x += f * 131.;
        let id = floor(p / size);
        let h = hash(id + f * 19.); let g = hash(id + f * 19. + 5.5);
        if (h > .15 + .24 * now()) { continue; }
        let o = p - (id + .28 + .44 * vec2f(g, hash(id + 2.2))) * size;
        let w = turn(o, g * 40. + t * (.4 + g) * select(-1., 1., g > .5));
        let flip = cos(t * (1.2 + 5. * h) + g * 50.);
        let half_ = vec2f(3.2 + 1.8 * f, (2.4 + 1.3 * f) * max(abs(flip), .18));
        // A leaf with a point at one end.
        let e = length(vec2f(w.x, w.y * (1. + .5 * smoothstep(0., 1., w.x / half_.x))) / half_) - 1.;
        let m = smoothstep(.22, -.12, e);
        let vein = 1. - .35 * exp(-w.y * w.y * 3.);
        let color = mix(vec3f(1., .24, .44), vec3f(1., .55, .68), g) * vein * (.30 + .45 * abs(flip)) * (.45 + .55 * now() + .25 * pulse());
        c = vec4f(mix(c.rgb, color, m), max(c.a, m));
    }
    return c;
}

// Three ways to play for the trees and for the stripes; every sixteen beats one goes over into the next.
fn tree_play(k: u32, depth: f32) -> f32 {
    if (k % 3u == 0u) { return .75 * level(mix(.5, .05, depth)); }
    if (k % 3u == 1u) { return .85 * hit(since() * 2.4 - depth, 1.4) * (.35 + .65 * now()); }
    return .5 * (.5 + .5 * sin(trip() * .9 - depth * 5.)) * (.4 + .6 * now());
}
fn key_play(k: u32, n: f32, l: f32, z: f32) -> f32 {
    let s = since();
    if (k % 3u == 0u) { return l * smoothstep(.25, -.25, z - l * 1.1) * 1.2; }
    if (k % 3u == 1u) { return select(.10, exp(-s * 1.4) * smoothstep(0., .10, s), (u32(n) + beats()) % 2u == 0u) * (.35 + .65 * now()); }
    return 1.1 * exp(-pow((z - fract(trip() * .16 + n * .1) * 1.5 + .2) / .20, 2.)) * (.35 + .8 * l);
}
fn street(q: vec2f) -> vec3f { // all but floor and screens
    let on = pic(lit, q);
    let off = pic(dark, q);
    let white = pic(accent, q);
    let glow = pic(screens, q);
    let more = max(on - off * .3, vec3f(0.));
    let mark = textureLoad(bulbs, vec2i(clamp(q, vec2f(0.), PIC - 1.)), 0).rg * 255.;
    let x = abs(q.x - 833.);
    let t = frame.time;
    let s = since();
    let b = beats();
    let n = floor(mark.x / 4. + .5);
    var v = .32 + .36 * now() + .18 * pulse();
    if (mark.y > 40. && mark.y < 120.) {
        let k = (b / 16u) % 3u;
        if (k == 0u) { v = .30 + 1.15 * level(clamp(x / 760., 0., 1.) * .85); }
        else if (k == 1u) { v = .25 + 1.2 * pow(.5 + .5 * cos((n / 6. - trip() * .9) * TAU), 2.); }
        else { v = .30 + 1.1 * select(0., exp(-s * 1.5), (u32(n) + b) % 2u == 0u) + .15 * pulse(); }
        v *= .6 + .6 * now();
    } else if (mark.y > 120.) {
        // Every lantern is a note, low ones outside.
        let k = (b / 16u) % 2u;
        let l = level(1. - clamp(x / 520., .05, 1.));
        v = .42 + 1.25 * select(l, select(0., exp(-s * 1.3), (u32(n) + b) % 3u == 0u) + .3 * l, k == 1u);
    } else if (q.y < 445.) {
        // Windows: whole rooms go brighter and darker with the notes.
        let id = floor(q / vec2f(24., 13.));
        v = .42 + .20 * now() + .55 * level(hash(id)) * step(.4, hash(id + 7.));
    } else {
        v = .48 + .34 * now() + .16 * pulse() + .22 * (noise(vec2f(t * 5., floor(q.x / 46.) * 7.)) - .5);
    }
    var c = more * v * 1.15;
    // The cherry trees, from the stage outwards.
    let depth = smoothstep(260., 760., x);
    let bright = .34 + .28 * now() + mix(tree_play(b / 16u + 2u, depth), tree_play(b / 16u, depth), change());
    let own = off / max(max(off.r, max(off.g, off.b)), .004);
    let tree = smoothstep(.02, .3, textureSampleLevel(parts, linear, q / PIC, 0.).r);
    let lamp = mix(duo(false) * 1.1 + .05, mix(vec3f(1., .34, .60), duo(false), .30), tree);
    c += white * mix(vec3f(1.), own, .5) * lamp * bright * 1.25;
    // Light of the screens on everything.
    let sky_ = air(q.x);
    c += glow * mix(vec3f(1.), own, .4) * sky_ * 1.5 + off * (sky_ * .8 + .06);
    // Red lamps on the roofs, as every high house has here.
    let blink = pow(.5 + .5 * sin(t * 1.6), 3.);
    for (var i = 0; i < 2; i++) { let o = q - vec2f(select(774., 851., i == 1), 183.); c += RED * exp(-dot(o, o) / 5.) * blink * 1.6; }
    return c;
}
fn crossing(q: vec2f) -> vec3f {
    let on = pic(lit, q);
    let off = pic(dark, q);
    let glow = pic(screens, q);
    let deep = q.y - 612.;
    let t = frame.time;
    let s = since();
    let torn = noise(vec2f(q.x * .05, q.y * .30 / (1. + deep * .006))) - .5;
    let fine = noise(vec2f(q.x * .22, q.y * .55)) - .5;
    var c = off * .16 + max(on - off * .3, vec3f(0.)) * (.28 + .42 * now() + .20 * pulse());
    // The wet stone holds the screens above it, each in its own colors.
    let up = 560. - deep * 1.45;
    let look = vec2f(q.x + (torn * 26. + fine * 16.) * (.4 + deep * .004), up + torn * 60. + fine * 40.);
    let m = seen(look, 12. + deep * .05, 34. + deep * .16, 1.5) + seen(vec2f(look.x, 250.), 26., 105., 3.) * .06;
    let mean = m.rgb / max(m.a, .02);
    let wet = dot(glow, vec3f(.33));
    c += mix(air(q.x) * .8, mean, smoothstep(.01, .25, m.a)) * wet * 2.1;
    let shine = (.25 + 1.0 * noise(vec2f(q.x * .13, q.y * .25) + 3.)) * smoothstep(-4., 40., deep);
    c += m.rgb / 9. * shine * .55;
    // The stripes are keys: low notes in the middle.
    let mark = textureLoad(bulbs, vec2i(clamp(q, vec2f(0.), PIC - 1.)), 0).rg * 255.;
    if (mark.y > 220.) {
        let n = floor(mark.x / 4. + .5);
        let far = abs(n - 5.5) - .5;
        let l = level(far / 4. * .8 + .03);
        let z = clamp((q.y - 688.) / 253., 0., 1.);
        let k = beats() / 16u;
        let on_ = mix(key_play(k + 2u, n, l, z), key_play(k, n, l, z), change());
        c += off * mix(duo(false), duo(true), clamp(far / 4., 0., 1.)) * on_ * 9.;
    }
    c += off * spots(q) * 2.5 + off * air(q.x) * .6;
    // The lamps of the stage in the wet stone.
    for (var i = 0; i < 6; i++) {
        var from_ = array<f32, 6>(633., 681., 666., 1006., 986., 1039.);
        let r = q.x - (833. + (from_[i] - 833.) * (1. + deep * .0006)) + (torn + fine) * 20.;
        c += duo(i == 1 || i == 4) * exp(-r * r / (90. + deep * 1.6)) * exp(-deep / 190.) * shine * (.08 + .20 * now() + .20 * pulse()) * .8;
    }
    return c;
}
@fragment fn draw(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let q0 = at.xy / frame.size * PIC;
    let q = wind(q0);
    let what = textureSampleLevel(parts, linear, q / PIC, 0.);
    var c = vec3f(0.);
    if (what.g > .5) { c = crossing(q); }
    else {
        c = street(q);
        let now_ = textureSampleLevel(show, linear, q / PIC, 0.);
        c = mix(c, now_.rgb / max(now_.a, .2) * 1.05, what.b * step(.01, now_.a));
        // Smoke round the stage, in the colors of the lamps.
        let m = fbm(vec2f(q0.x * .006 + frame.time * .05, q0.y * .012 + frame.time * .05));
        let o = (q0 - vec2f(833., 540.)) / vec2f(330., 150.);
        c += (duo(false) * smoothstep(960., 640., q0.x) + duo(true) * smoothstep(700., 1020., q0.x)) * smoothstep(.35, .8, m) * exp(-dot(o, o)) * (.03 + .10 * now()) * (1. - .7 * what.b);
        c += beams(q0) * mix(1., .55, what.b);
    }
    let p = petals(q0);
    c = mix(c, p.rgb, p.a);
    return vec4f(c * 1.1, 1.);
}
