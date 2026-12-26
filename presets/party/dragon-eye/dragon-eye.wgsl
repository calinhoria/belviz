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

// A huge eye in the wall. It looks round the room, its pupil opens with the bass and its iris burns with the spectrum.
fn look(n: u32) -> vec2f { return vec2f(hash(vec2f(f32(n), 3.)) * 2. - 1., hash(vec2f(f32(n), 9.)) * 2. - 1.) * vec2f(.46, .17); }
fn scales(p: vec2f) -> vec3f { // the way to the middle of the scale, and to its edge
    let i = floor(p);
    var best = vec2f(9.);
    var one = 9.;
    var two = 9.;
    for (var y = -1; y <= 1; y++) { for (var x = -1; x <= 1; x++) {
        let c = i + vec2f(f32(x), f32(y));
        let o = c + .5 + .38 * (vec2f(hash(c), hash(c + 31.)) * 2. - 1.) - p;
        let d = dot(o, o);
        if (d < one) { two = one; one = d; best = o; } else if (d < two) { two = d; }
    } }
    return vec3f(best, sqrt(two) - sqrt(one));
}
@fragment fn draw(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let p = place(at.xy);
    let t = frame.time;
    // A new place to look at every four beats.
    let n = beats() / 4u;
    let moved = select(1., smoothstep(0., .22, since()), beats() % 4u == 0u);
    let gaze = mix(look(n + 511u), look(n + 512u), moved) + .012 * vec2f(sin(t * 1.7), cos(t * 2.3));
    let shut = select(0., smoothstep(0., .09, since()) * smoothstep(.34, .13, since()), beats() % 16u == 8u);
    let open = (mix(.66, 1., smoothstep(.1, .7, now())) + .07 * pulse()) * (1. - shut);
    let x = clamp(abs(p.x + .04 * p.y) / 1.52, 0., 1.);
    let arch = 1. - pow(x, 2.1);
    let above = p.y - gaze.y * .30 - .80 * open * arch;
    let below = -.62 * mix(.75, 1., open) * (1. - shut * .3) * arch + gaze.y * .15 - p.y;
    let lid = max(above, below);
    let hot = ink(1.);
    let cool = ink(0.);
    let q = (p - gaze) / vec2f(1. - .25 * abs(gaze.x), 1.);
    let r = length(q) / .60;
    let a = atan2(q.x, -q.y);
    var c = vec3f(0.);
    if (lid < .01) {
        // The white of the eye is an ember with veins.
        let way = q / max(length(q), .01) * 4.5 + (vec2f(fbm(p * 4.), fbm(p * 4. + 20.)) - .5) * 1.7;
        let vein = abs(noise(way + 40.) - .5);
        c = cool * (.020 + .16 * smoothstep(.045, .0, vein) * smoothstep(1.0, 1.7, r)) * smoothstep(3.2, 1.0, r) * (.7 + .9 * bass());
        // Fibres: long noise along the radius, bent by slower noise.
        let l = level(abs(a) / PI);
        let around = vec2f(cos(a), sin(a));
        let sway = fbm(around * 2.2 + r * 1.3 - t * .10) * .55;
        let b = turn(around, sway * .35);
        let fine = noise(b * 26. + vec2f(r * 1.4 - t * .35, 0.));
        let big = noise(b * 9. + vec2f(0., r * 2.1 - t * .5));
        let fibre = pow(fine * .55 + big * .55, 2.2) * 2.6;
        let reach = .42 + .58 * l;
        let burn = smoothstep(reach + .16, reach - .22, r);
        let iris = mix(hot * 1.5 + .12, cool, smoothstep(.25, .95, r)) * fibre * (.30 + 1.7 * burn + .5 * pulse()) + hot * burn * burn * .22;
        let ring = smoothstep(1.02, .90, r);
        c = mix(c, iris * mix(.35, 1., smoothstep(1., .82, r)), ring);
        // The slit.
        let tall = clamp(1. - pow(abs(q.y) / .53, 2.), 0., 1.);
        let slit = abs(q.x) - (.028 + .20 * bass() + .04 * pulse()) * tall;
        c *= mix(1., smoothstep(-.004, .016, slit), smoothstep(0., .05, tall));
        c += hot * exp(-max(slit, 0.) * 30.) * smoothstep(-.004, .012, slit) * tall * (1. + 1.5 * bass());
        // Round and wet: shade under the lid, and two lights on it.
        c *= smoothstep(.02, -.30, above) * .8 + .2;
        let g = (p - gaze * .55 - vec2f(-.24, .27)) * vec2f(1., 1.35);
        c += vec3f(1., .97, .92) * (smoothstep(.115, .075, length(g)) * 1.5 * smoothstep(.2, -.1, g.x * g.y * 40.));
        c *= smoothstep(.01, -.01, lid);
    }
    if (lid > -.012) {
        // Scales, lit by the eye; they are lost in the dark away from it.
        let out = max(lid, 0.);
        let s = scales(p * vec2f(6.5, 8.5) * (1. + .25 * out) + vec2f(0., out * 2.));
        let toward = normalize(vec2f(-p.x * .5, select(1., -1., above > below)) + 1e-4);
        let lean = dot(-s.xy, toward);
        let bump = pow(clamp(lean * 1.5 + .50, 0., 1.3), 2.4) + 1.6 * pow(clamp(lean * 1.7 + .42, 0., 1.), 12.);
        let skin = mix(hot, cool, smoothstep(.0, .35, out)) * (.55 + .6 * hash(floor(p * 9.))) * bump * smoothstep(.02, .16, s.z) * exp(-out * 5.);
        let rim = exp(-out * 38.) * (hot + .15);
        c += (skin * (.16 + .75 * bass() + .5 * pulse()) + rim * (.35 + .6 * now())) * smoothstep(-.012, .004, lid) * smoothstep(1.75, 1.1, abs(p.x));
    }
    return vec4f(c * 1.25, 1.);
}
