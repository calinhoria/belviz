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

// A New York discotheque in 1977. The room is two pictures, all lights on and all lights off; every bulb, tile and
// mirror is switched between them. The mirror ball, its spots of light and the beams are computed in the room's space.
@group(1) @binding(10) var lit: texture_2d<f32>;
@group(1) @binding(11) var dark: texture_2d<f32>;
@group(1) @binding(12) var bulbs: texture_2d<f32>; // the nearest bulb, the next one, and how much of that
@group(1) @binding(13) var parts: texture_2d<f32>; // glass of the tiles, arches, mirrored columns
// All places are in pixels of the pictures. The room is measured in tiles of the floor; the eye is at 0.
const PIC = vec2f(1672., 941.);
const EYE = vec2f(830.6, 563.);
const LENS = 947.;
const DEEP = 1.69;
const BALL = vec3f(.045, 3.14, 8.5);
const WIDE = 1.35;
fn linear_of(c: vec3f) -> vec3f { return c * (c * (c * .305306 + .682171) + .012523); }
fn pic(t: texture_2d<f32>, q: vec2f) -> vec3f { return linear_of(textureSampleLevel(t, linear, q / PIC, 0.).rgb); }
fn paint(k: f32) -> vec3f {
    var c = array<vec3f, 5>(vec3f(1., .012, .025), vec3f(1., .30, .008), vec3f(.95, .01, .42), vec3f(.03, .13, 1.), vec3f(1., .10, .01));
    return c[u32(k * 4.99)];
}
// --- the dance floor: x to the right, y away from us ---
fn tile(id: vec2f, k: u32) -> vec4f {
    let b = beats();
    let s = since();
    let middle = vec2f(-.5, 9.5);
    if (k == 0u) {
        // All tiles change color on the beat, every second one is bright.
        let on = fract((id.x + id.y + f32(b)) * .5) < .25;
        return vec4f(paint(hash(id + f32(b % 97u) * 3.1)), select(.10, .55 + .75 * exp(-s * 3.), on));
    }
    if (k == 1u) {
        // Rings run out from the middle of the floor.
        let d = length((id - middle) * vec2f(1., 1.));
        let r = d - s * 15.;
        let old = d - (s + .5) * 15.;
        return vec4f(paint(fract(f32(b) * .381 + step(d, s * 15.) * .4)), .10 + 1.3 * exp(-r * r * .35) + .5 * exp(-old * old * .2) + .30 * step(d, s * 15.) * exp(-s * 2.));
    }
    if (k == 2u) {
        // The floor is the spectrum: the columns of tiles light up away from us.
        let l = level(abs(id.x + .5) / 6.);
        let far = (id.y - 3.) / 12.;
        return vec4f(mix(paint(.95), select(vec3f(.95, .01, .42), vec3f(.03, .13, 1.), far > .55), smoothstep(.2, .5, far)), .06 + 1.15 * smoothstep(far - .03, far + .05, l));
    }
    // Stripes that run across it.
    let w = fract((id.x + id.y) * .125 - f32(b) * .125 - .125 * smoothstep(0., .18, s));
    return vec4f(paint(floor(w * 4.) / 4.), .12 + 1.0 * smoothstep(.0, .1, fract(w * 4.)) * smoothstep(1., .5, fract(w * 4.)) + .25 * pulse());
}
fn glass(at: vec2f) -> vec3f { // light of the floor at a place on it
    let id = floor(at);
    let k = part(4u);
    let f = fresh();
    var c = tile(id, k);
    var o = c.rgb * c.a;
    if (f < 1.) { let p = tile(id, (k + 3u) % 4u); o = mix(p.rgb * p.a, o, f); }
    return o * mix(.40, 1.15, now());
}
// --- the bulbs ---
fn bulb(n: u32) -> f32 {
    var start = array<u32, 5>(0u, 40u, 80u, 122u, 163u);
    var a = 0u;
    for (var i = 1u; i < 4u; i++) { if (n >= start[i]) { a = i; } }
    let many = f32(start[a + 1u] - start[a]);
    let i = f32(n - start[a]);
    let x = (i + .5) / many;
    let s = since();
    let b = beats();
    let k = (b / 16u + 1u) % 4u;
    var v = 0.;
    if (k == 0u) {
        // Every third one, chasing round the arch.
        let run = trip() * 5. * select(1., -1., a % 2u == 1u);
        v = pow(.5 + .5 * cos((i - run) * TAU / 4.), 2.) * 1.3;
    } else if (k == 1u) {
        // A meter: up both legs to the top.
        let up = 1. - abs(x * 2. - 1.);
        v = smoothstep(up - .02, up + .03, level(.05 + .28 * f32(a)) * 1.04) * 1.15 + .05;
    } else if (k == 2u) {
        // Every beat comes from the back of the room to us.
        let d = s * 9. - (3. - f32(a)) * .9;
        v = .10 + 1.5 * smoothstep(-.2, .3, d) * exp(-max(d, 0.) * .55);
    } else {
        v = .08 + 1.25 * step(fract((i + f32(b)) * .5), .25) * exp(-s * 1.3) + .5 * pulse();
    }
    return v * mix(.45, 1.1, now());
}
// --- the mirror ball ---
fn rough(p: vec3f) -> f32 { return hash(p.xy * 1.7 + p.z * 5.3); }
// Mirrors of the ball: rows from pole to pole. Gives the middle of the mirror, and the way to its edge.
fn mirror(n: vec3f) -> vec4f {
    let rows = 25.;
    let lat = acos(clamp(n.y, -1., 1.)) / PI * rows;
    let row = floor(lat);
    let mid = (row + .5) / rows * PI;
    let many = max(floor(sin(mid) * rows * 2.), 3.);
    let lon = (atan2(n.z, n.x) / TAU + .5) * many;
    let one = floor(lon);
    let a = ((one + .5) / many - .5) * TAU;
    let e = max(abs(fract(lat) - .5), abs(fract(lon) - .5)) * 2.;
    return vec4f(cos(a) * sin(mid), cos(mid), sin(a) * sin(mid), e);
}
fn spin_y(v: vec3f, a: f32) -> vec3f { let r = turn(v.xz, a); return vec3f(r.x, v.y, r.y); }
fn angle() -> f32 { return frame.time * .22 + trip() * .10; }
fn around(p: vec3f, d: vec3f) -> vec3f { // what a mirror sees of the room
    var c = vec3f(.010, .006, .012);
    if (d.y < -.05) {
        let t = -(DEEP + p.y) / d.y;
        let h = p + d * t;
        c += glass(vec2f(h.x - .093, h.z + .1)) * 1.5 * exp(-t * .05) * step(abs(h.x), 7.);
    } else {
        let g = floor(vec2f(atan2(d.x, -d.z) * 9., d.y * 11.));
        let q = hash(g + 3.);
        c += (paint(hash(g)) + .06) * step(.74, q) * (.10 + 1.0 * level(q)) + vec3f(.10, .09, .13) * noise(d.xy * 5. + d.z * 3.) * (.5 + d.y);
    }
    // Four strong spotlights that cannot be seen.
    let a = max(dot(d, normalize(vec3f(-.55, .42, -.72))), 0.); let b = max(dot(d, normalize(vec3f(.72, .30, -.62))), 0.);
    let e = max(dot(d, normalize(vec3f(.10, -.35, -.93))), 0.); let f = max(dot(d, normalize(vec3f(-.2, .85, -.5))), 0.);
    return c + vec3f(1., .93, .85) * (pow(a, 60.) * 9. + pow(f, 40.) * 4. + pow(a, 9.) * .22) + vec3f(.55, .60, 1.) * (pow(b, 60.) * 8. + pow(b, 9.) * .20) + vec3f(1., .25, .75) * pow(e, 70.) * 4.;
}
fn ball(dir: vec3f) -> vec4f {
    let b = dot(dir, BALL);
    let miss = dot(BALL, BALL) - b * b;
    let off = sqrt(max(miss, 0.));
    if (off > WIDE) { return vec4f(0.); }
    let p = dir * (b - sqrt(WIDE * WIDE - miss));
    let n = (p - BALL) / WIDE;
    let turned = spin_y(n, angle());
    let m = mirror(turned);
    // Each mirror is glued on a little crooked.
    let bent = normalize(m.xyz + (vec3f(rough(m.xyz), rough(m.yzx + 4.), rough(m.zxy + 9.)) - .5) * .085 + (turned - m.xyz) * .25);
    let flat_ = spin_y(bent, -angle());
    var c = around(p, reflect(dir, flat_)) * (.75 + .5 * rough(m.xyz + 2.));
    c = c * smoothstep(.98, .84, m.w) + vec3f(.004);
    c += vec3f(.05, .04, .06) * pow(1. - max(dot(-dir, n), 0.), 3.);
    return vec4f(c, smoothstep(WIDE, WIDE - .012, off));
}
// Spots of light that the ball throws on the room.
fn spots(p: vec3f) -> vec3f {
    let v = p - BALL;
    let far = length(v);
    let d = spin_y(v / far, angle() * 1.0);
    let rows = 17.;
    let lat = acos(clamp(d.y, -1., 1.)) / PI * rows;
    let row = floor(lat);
    let many = max(floor(sin((row + .5) / rows * PI) * rows * 1.9), 3.);
    let lon = (atan2(d.z, d.x) / TAU + .5) * many + .5 * (row % 2.);
    let one = floor(lon);
    let h = hash(vec2f(row, one));
    let q = vec2f(fract(lon) - .5 + (h - .5) * .4, fract(lat) - .5 + (fract(h * 7.) - .5) * .4) * vec2f(1., 1.);
    let s = smoothstep(.17, .09, length(q)) * step(.25, h);
    let tint = select(vec3f(1., .90, .78), paint(fract(h * 13.)) * 1.3 + .1, h > .72);
    return tint * s * 5. / (4. + far) ;
}
fn seg(q: vec2f, a: vec2f, b: vec2f) -> vec2f { let u = b - a; let h = dot(q - a, u) / dot(u, u); return vec2f(h, length(q - a - u * clamp(h, 0., 1.))); }

@fragment fn draw(@builtin(position) at: vec4f) -> @location(0) vec4f {
    var q = at.xy / frame.size * PIC;
    let t = frame.time;
    // The cones of the big loudspeakers move with the bass.
    for (var i = 0; i < 2; i++) {
        let c = vec2f(select(560.5, 1111., i == 1), 562.5);
        let r = length(q - c) / 40.;
        if (r < 1.) { q = c + (q - c) * (1. - (.13 * bass() + .10 * pulse()) * (1. - r * r)); }
    }
    let on = pic(lit, q);
    let off = pic(dark, q) * .55;
    let what = textureSampleLevel(parts, linear, q / PIC, 0.).rgb;
    let house = .25 + .45 * now() + .30 * pulse();
    var c = mix(off, on, house * .75);
    // Arches.
    if (what.g > .004) {
        let id = textureLoad(bulbs, vec2i(clamp(q, vec2f(0.), PIC - 1.)), 0).rgb * 255. + .5;
        let v = mix(bulb(u32(id.x)), bulb(u32(id.y)), id.z / 255.);
        c = mix(c, off + max(on - off, vec3f(0.)) * v * 1.35, what.g);
    }
    // Mirrored columns: every mirror goes its own way.
    if (what.b > .004) {
        let g = floor(q / vec2f(12., 14.));
        let h = hash(g + 11.);
        let w = .5 + .5 * sin(h * 40. + t * (.8 + 2.2 * h) + angle() * 6.);
        let flash = paint(hash(g + floor(t * .7 + h * 9.))) * step(.74, h) * w * w * (.15 + 1.3 * level(h * 3. - 2.2)) * (.06 + 3. * dot(on + off, vec3f(.34)));
        c = mix(c, off * 1.3 + on * (.15 + 1.7 * w * w * house) + flash, what.b);
    }
    // Lamps on the tables.
    for (var i = 0; i < 4; i++) {
        var spot = array<vec3f, 4>(vec3f(110., 551., 20.), vec3f(330., 554., 12.), vec3f(1344., 554., 12.), vec3f(1562., 549., 20.));
        let d = length(q - spot[i].xy) / spot[i].z;
        let v = .45 + .55 * level(.1 + .2 * f32(i));
        c = mix(c, on * v * 1.2, smoothstep(1.35, .95, d)) + vec3f(1., .45, .14) * .16 * v * exp(-d * .9);
    }
    // The floor.
    let dir = normalize(vec3f(q.x - EYE.x, EYE.y - q.y, LENS));
    let on_floor = what.r > .003;
    if (on_floor) {
        let z = 1600. / (q.y - EYE.y);
        let g = vec2f((q.x - EYE.x) * z / LENS - .093, z + .1);
        let grain = what.r / .7;
        let e = abs(fract(g) - .5) * 2.;
        let bulge = 1.12 - .35 * max(e.x, e.y) * max(e.x, e.y);
        c = off * .8 + glass(g) * grain * grain * bulge * .95;
        // The bulbs and the ball mirrored in the glass.
        let up = vec2f(q.x, 2. * 664. - q.y + 30.);
        c += pic(lit, vec2f(up.x + 2.5 * sin(q.y * .16 + t), clamp(up.y - 130., 0., 660.))) * .028 * house;
    }
    // Where this place is in the room, for the light of the ball.
    let k = min(min(select(5., -DEEP, dir.y < 0.) / select(dir.y, 1e-4, abs(dir.y) < 1e-4), 8.8 / max(abs(dir.x), 1e-4)), 17.5 / dir.z);
    let place_ = dir * k;
    let shine = spots(place_) * (.22 + .55 * now() + .45 * pulse());
    let grey = dot(on, vec3f(.3, .5, .2));
    c += shine * (select(.16, .38, on_floor) + min(grey * 1.4, .5));
    // Smoke that is lit from the stage.
    let smoke = fbm(q * vec2f(.0042, .0075) + vec2f(t * .035, t * .05));
    let mist = smoothstep(.30, .75, smoke);
    // Five beams from the back.
    for (var i = 0; i < 5; i++) {
        var from_ = array<f32, 5>(648., 748., 832., 916., 1011.);
        var tint = array<vec3f, 5>(vec3f(1., .34, .02), vec3f(1., .02, .55), vec3f(1., .02, .02), vec3f(1., .34, .02), vec3f(.04, .20, 1.));
        let f = f32(i);
        let l = level(.04 + f * .21);
        let a = vec2f(from_[i], 381.);
        let swing = .62 * sin(t * .55 + f * 1.3 + f32(beats() / 4u) * 1.7) + (f - 2.) * -.10;
        let b = a + vec2f(sin(swing), cos(swing)) * 330.;
        let h = seg(q, a, b);
        let w = 5. + 62. * clamp(h.x, 0., 1.);
        let v = exp(-pow(h.y / w, 2.) * 2.2) * smoothstep(1., .1, h.x) * smoothstep(-.02, .02, h.x);
        c += tint[i] * v * (.25 + .9 * mist) * (.10 + 1.25 * l * l) * .85;
        let d = length(q - a) / 12.;
        c = mix(c, on * (.2 + 1.6 * l), smoothstep(1.2, .8, d)) + tint[i] * .5 * l * exp(-d * d * .35);
    }
    // Rays from the ball in the smoke, and the ball itself.
    let mid = vec2f(EYE.x + BALL.x / BALL.z * LENS, EYE.y - BALL.y / BALL.z * LENS);
    let o = q - mid;
    let r = length(o);
    let a = atan2(o.y, o.x);
    let beam = pow(noise(vec2f(cos(a), sin(a)) * 7. + vec2f(angle() * 2., 3.)), 5.) * 2.6 + pow(noise(vec2f(cos(a), sin(a)) * 13. - vec2f(angle() * 3., 9.)), 6.) * 3.;
    if (!on_floor) { c += mix(vec3f(1., .72, .55), vec3f(.75, .55, 1.), noise(vec2f(a * 2., 1.))) * beam * exp(-max(r - 150., 0.) * .0052) * (.05 + .40 * mist) * (.08 + .50 * pulse() + .25 * now()); }
    if (q.y < mid.y) { c = mix(c, vec3f(.05, .035, .03) * (1. + .6 * sin(q.y * 1.1)), smoothstep(2.6, 1.4, abs(o.x - .5))); }
    let s = ball(dir);
    c = mix(c, s.rgb * (.55 + .5 * now() + .45 * pulse()), s.a);
    return vec4f(c * 1.15, 1.);
}
