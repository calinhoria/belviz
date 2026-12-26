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

// A ballroom with a liquid light show in 1967. The hall is one picture in plain white; all its color is light that is
// computed: oil and ink on the screens, the arches that pass their colors on, the globes and the footlights.
@group(1) @binding(10) var dark: texture_2d<f32>;
@group(1) @binding(11) var ribs: texture_2d<f32>; // number of the arch, and how far across it
@group(1) @binding(12) var parts: texture_2d<f32>; // screens, stage, floor
const PIC = vec2f(1672., 941.);
const EYE = vec2f(836., 598.);
fn linear_of(c: vec3f) -> vec3f { return c * (c * (c * .305306 + .682171) + .012523); }
fn pic(t: texture_2d<f32>, q: vec2f) -> vec3f { return linear_of(textureSampleLevel(t, linear, q / PIC, 0.).rgb); }
fn dye(n: i32) -> vec3f {
    var c = array<vec3f, 7>(vec3f(1., .008, .23), vec3f(.95, .055, .0), vec3f(1., .42, .0), vec3f(.0, .42, .33), vec3f(.13, .008, .42), vec3f(.70, .015, .62), vec3f(1., .17, .0));
    return c[u32(((n % 7) + 7) % 7)];
}
fn blend(a: vec3f, b: vec3f, t: f32) -> vec3f { return mix(a, b, clamp(t, 0., 1.)); }
// A number that belongs to the part of sixteen beats, eased from the last one.
fn mood(a: vec4f) -> f32 { let k = part(4u); return mix(a[(k + 3u) % 4u], a[k], smoothstep(0., 1., clamp((f32(beats() % 16u) + min(since() * 2., 1.)) / 2., 0., 1.))); }

// --- oil and ink between two glass plates ---
fn drops(p: vec2f, seed: f32, big: f32, shift: i32) -> vec4f { // color, and how deep inside a drop
    let id = floor(p);
    let t = frame.time;
    var tint = vec3f(0.); var all = 1e-6; var sum = 0.;
    for (var y = -1; y <= 1; y++) { for (var x = -1; x <= 1; x++) {
        let c = id + vec2f(f32(x), f32(y));
        let h = hash(c + seed); let g = hash(c + seed + 17.7);
        let at = c + .5 + .34 * vec2f(sin(t * (.25 + .3 * h) + g * 40.), cos(t * (.2 + .3 * g) + h * 40.));
        let r = big * (.35 + .75 * g) * (.72 + .55 * level(h * .9)) * step(.22, h);
        let d = r - length(p - at);
        sum += exp(d * 9.);
        let w = exp(min(d, 1.) * 16.);
        tint += dye(array_of(i32(h * 97.)) + shift) * w; all += w;
    } }
    return vec4f(tint / all, log(max(sum, 1e-5)) / 9.);
}
fn liquid(p0: vec2f) -> vec3f {
    let t = frame.time;
    let go = trip();
    // The plates are pressed together on every beat, and turned a little.
    var p = p0 * (1. - .07 * pulse());
    let swirl = mood(vec4f(.55, 1.25, .75, 1.6));
    for (var i = 0; i < 3; i++) {
        let f = 1. + f32(i) * .9;
        p += swirl * .30 / f * vec2f(sin(p.y * 1.5 * f + go * .16 + f32(i) * 2.), cos(p.x * 1.3 * f - go * .13 + f32(i)));
    }
    let shift = i32(beats() / 32u);
    let ink_ = fbm(p * .75 + vec2f(go * .05, -t * .04));
    let vein = fbm(p * 1.6 + ink_ * 3. + 9.);
    // The ground: violet and magenta, with streams of orange.
    // Only colors that stay clean when they run into each other.
    let odd = shift % 2 == 1;
    var c = blend(dye(4) * .8, dye(select(5, 0, odd)), smoothstep(.38, .62, ink_));
    c = blend(c, dye(select(0, 1, odd)) * .9, smoothstep(.55, .72, vein) * .8);
    let stream = 1. - abs(2. * fbm(p * .55 + vein * .5 + vec2f(-go * .04, 4.)) - 1.);
    c = blend(c, blend(dye(1), dye(2), vein * 1.6 - .3), smoothstep(.86, .90, stream));
    c *= .16 + 1.0 * vein * vein;
    c *= mix(1., .35, smoothstep(.835, .86, stream) * smoothstep(.885, .86, stream));
    // Large drops, then small ones in between.
    let a = drops(p * .62 + vec2f(go * .035, 0.), 3., .56, shift);
    let rings = mood(vec4f(0., 0., 1., 0.));
    let edge = a.w;
    var o = a.rgb;
    let ripple = fract(edge * 5.5 - go * .55);
    o = blend(o, dye(4 + shift) * .7, smoothstep(.46, .54, ripple) * smoothstep(1., .92, ripple) * rings);
    o *= .34 + 1.05 * smoothstep(0., .50, edge) + .30 * (fbm(p * 4.) - .5);
    c = blend(c, c * .18, smoothstep(-.055, -.01, edge));
    c = blend(c, o, smoothstep(-.012, .012, edge));
    c += (a.rgb + .10) * exp(-pow((edge - .035) * 38., 2.)) * .55;
    let b = drops(p * 2.1 + vec2f(-go * .06, go * .05), 41., .27, shift + 1);
    let e = b.w / 2.1 * .62;
    let s = b.rgb * (.45 + 7. * max(e, 0.));
    c = blend(c, c * .25, smoothstep(-.028, -.006, e) * .9);
    c = blend(c, s, smoothstep(-.006, .006, e));
    return c * (.45 + .55 * now() + .30 * pulse());
}
fn array_of(n: i32) -> i32 { var a = array<i32, 6>(2, 3, 1, 0, 2, 6); return a[u32(((n % 6) + 6) % 6)]; }
// --- the arches ---
fn rib(at: vec2i, q: vec2f) -> vec3f {
    let m = textureLoad(ribs, clamp(at, vec2i(0), vec2i(1671, 940)), 0).rg * 255.;
    let i = i32(m.r / 32. + .5) - 1;
    let f = m.g / 255.;
    // Colors go from arch to arch, out of the wall towards us; the new one flows across.
    let k = mood(vec4f(0., 1., 0., 0.));
    let b = beats();
    let every = select(2u, 1u, part(4u) == 3u);
    let n = i32(b / every);
    let run = select(1., smoothstep(0., .42, since()), b % every == 0u);
    let flow_ = smoothstep(-.03, .03, f - 1. + run * 1.06);
    var c = blend(dye(i + n - 1), dye(i + n), flow_);
    // Second pattern: stripes in every arch.
    let a = atan2(q.x - 836., 640. - q.y);
    let stripe = fract((f + f32(i)) * 1.5 + trip() * .45);
    c = blend(c, dye(i + n + 2), smoothstep(.46, .54, stripe) * smoothstep(1., .94, stripe) * k);
    // Third: pieces that wander round, every other arch the other way.
    let w = fract(a * 1.6 * select(1., -1., i % 2 == 0) + trip() * .16);
    c = blend(c, dye(i + n + 3), smoothstep(.48, .52, w) * smoothstep(1., .96, w) * mood(vec4f(0., 0., 1., 0.)));
    let l = level(clamp(f32(6 - i) / 6., 0., 1.) * .85);
    let d = since() * 11. - f32(6 - i);
    return c * (.45 + .65 * f) * (.13 + .17 * now() + .70 * l * l + .55 * smoothstep(-.4, .4, d) * exp(-max(d, 0.) * .45) * now());
}
fn globes(q: vec2f) -> vec4f {
    var at = array<vec4f, 4>(vec4f(834.8, 117., 84., 77.), vec4f(833.8, 275., 49.5, 41.), vec4f(833., 352., 31.5, 23.), vec4f(832., 396.5, 21.5, 15.5));
    var c = vec4f(0.);
    for (var i = 0; i < 4; i++) {
        let o = (q - at[i].xy) / at[i].zw;
        let r = length(o);
        let b = f32(i32(beats()) % 4);
        let v = .50 + .45 * level(.04 + .2 * f32(i)) + .75 * select(0., exp(-since() * 2.2), (3 - i) == i32(b)) + .2 * pulse();
        let color = dye(array_of(i + i32(beats() / 8u)));
        let inside = smoothstep(1.03, 1.03 - 2.5 / at[i].z, r);
        let ball = (color * (.55 + .75 * (1. - r * r)) + (color + .12) * .5 * exp(-r * r * 5.)) * v * 1.25;
        c = vec4f(mix(c.rgb, ball, inside), max(c.a, inside));
        c += vec4f(color * v * .16 * exp(-max(r - 1., 0.) * 1.5) * (1. - inside), 0.);
    }
    return c;
}
fn footlight(i: i32) -> f32 {
    let k = part(2u);
    let one = select(level(abs(f32(i) - 3.) / 3. * .8), exp(-since() * 1.5) * f32((u32(i) + beats()) % 2u) + .15, k == 1u);
    return .25 + 1.1 * one;
}
// The whole hall but the floor.
fn hall(q: vec2f) -> vec3f {
    let what = textureSampleLevel(parts, linear, q / PIC, 0.).rgb;
    let work = pic(dark, q);
    let white = dot(work, vec3f(.333));
    let shade = pow(min(white * 1.4, 1.), 1.9);
    var c = vec3f(0.);
    // Arches, blended by hand between four points, since numbers cannot be.
    let g = q - .5; let i = vec2i(floor(g)); let f = fract(g);
    if (what.r < .99 && what.g < .99) {
        c = mix(mix(rib(i, q), rib(i + vec2i(1, 0), q), f.x), mix(rib(i + vec2i(0, 1), q), rib(i + vec2i(1, 1), q), f.x), f.y) * shade;
    }
    let dx = q.x - EYE.x;
    if (what.r > .01) {
        var p = (q - vec2f(836., 500.)) / 135.;
        if (abs(dx) > 452.) { p = vec2f(5000. / abs(dx) * sign(dx) + 20. * sign(dx), (q.y - 598.) * 5. / abs(dx)); }
        let edge = .06 + .94 * smoothstep(.12, .66, white);
        c = mix(c, liquid(p) * edge, clamp(what.r / max(1. - what.g, .02), 0., 1.));
    }
    // The band's things: dark wood against the light, lit from the feet.
    var foot = 0.; var lamp = 0.;
    var at = array<f32, 7>(498., 601., 720., 842., 963., 1085., 1185.);
    for (var n = 0; n < 7; n++) {
        let o = q - vec2f(at[n], 654.);
        let v = footlight(n);
        let r = length(o);
        lamp += v * (smoothstep(8.5, 6.5, r) * 2.2 + .42 * exp(-max(r - 7., 0.) / 11.));
        foot += v * exp(-dot(o * vec2f(1., .55), o * vec2f(1., .55)) / 5200.);
    }
    if (what.g > .01) {
        let tint = blend(dye(5), dye(1), noise(vec2f(q.x * .006 + trip() * .2, 3.)));
        var s = work * (vec3f(1.7, .62, .30) * foot * 1.5 + tint * (.9 + .9 * now()) + .10);
        // The skin of the big drum shows the beat.
        let o = (q - vec2f(842.5, 611.)) / 28.5;
        let r = length(o);
        let beat_ = blend(dye(i32(beats())), dye(i32(beats()) + 2), step(r, since() * 4.));
        s = blend(s, beat_ * (.35 + 1.0 * pulse()) * (1.1 - .4 * r), smoothstep(1., .94, r));
        c = mix(c, s, what.g);
    }
    let ball = globes(q);
    c = mix(c, vec3f(0.), ball.a) + ball.rgb;
    return c + vec3f(1., .20, .035) * lamp;
}
@fragment fn draw(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let q = at.xy / frame.size * PIC;
    let wet = textureSampleLevel(parts, linear, q / PIC, 0.).b;
    let dx = abs(q.x - EYE.x);
    let line = 670. + max(dx - 508., 0.) * .108;
    let deep = max(q.y - line, 0.);
    var c: vec3f;
    if (wet > .5) {
        // Polished wood: the hall upside down, drawn out by the boards.
        let work = pic(dark, q);
        let n = vec2f(q.x * .030 / (1. + deep * .005), q.y * .42 / (1. + deep * .012));
        let r1 = noise(n) - .5; let r2 = noise(n * vec2f(2.1, 1.6) + 31.) - .5;
        let look = vec2f(q.x + (r1 + .4 * r2) * (3. + deep * .07), line - deep * 1.25 + r2 * (4. + deep * .20));
        let grain = clamp(dot(work, vec3f(1., .8, .5)) * 14., .0, 1.);
        let light = hall(look);
        c = light * (.16 + .38 * grain) * mix(1., .60, smoothstep(40., 280., deep)) * (.55 + .9 * noise(n * vec2f(.8, 1.3) + 5.));
        c += work * (vec3f(.20, .05, .12) + light * .5);
    } else { c = hall(q); }
    // Warm smoke over the floor at the far end.
    let t = frame.time;
    let m = smoothstep(.25, .8, fbm(q * vec2f(.005, .012) + vec2f(t * .04, t * .02)));
    let low_ = exp(-abs(q.y - 655.) / 38.) * smoothstep(720., 380., dx);
    c += blend(dye(0), dye(1), noise(vec2f(q.x * .004 + t * .1, 1.))) * m * low_ * (.05 + .13 * now() + .08 * pulse());
    return vec4f(c * 1.05, 1.);
}
