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

// A warehouse in 1992. The hall is two pictures, one under plain work light and one under ultraviolet only. All other
// light is computed: the lasers, the moving lamps on the trusses, the white lamps, the smoke and the wet floor.
@group(1) @binding(10) var lit: texture_2d<f32>;
@group(1) @binding(11) var dark: texture_2d<f32>;
@group(1) @binding(12) var parts: texture_2d<f32>; // loudspeakers, columns, floor
const PIC = vec2f(1672., 941.);
const DESK = vec2f(837., 630.);
const FOOT = 738.;
const LASER = vec3f(.015, 1., .07);
const BLUE = vec3f(.025, .10, 1.);
const VIOLET = vec3f(.28, .02, 1.);
fn linear_of(c: vec3f) -> vec3f { return c * (c * (c * .305306 + .682171) + .012523); }
fn pic(t: texture_2d<f32>, q: vec2f) -> vec3f { return linear_of(textureSampleLevel(t, linear, q / PIC, 0.).rgb); }
fn power() -> f32 { return smoothstep(.12, .62, now()); }
// White lamps answer every second beat, one truss after the other from the back: never a hard strobe.
fn white(row: f32) -> f32 {
    let s = since() + select(0., .5, beats() % 2u == 1u);
    let d = s - (3. - row) * .07;
    return (.05 + 1.0 * smoothstep(-.02, .05, d) * exp(-max(d, 0.) * 4.5)) * (.25 + .85 * power());
}
var<private> soft: f32 = 1.; // wider in the wet floor
// One thin beam from o; dir is its angle from straight up. It widens as it comes towards us.
fn beam(q: vec2f, o: vec2f, dir: f32) -> f32 {
    let p = q - o;
    let v = vec2f(sin(dir), -cos(dir));
    let along = dot(p, v);
    if (along < 0.) { return 0.; }
    let off = abs(p.x * v.y - p.y * v.x);
    let w = (1.0 + along * .0030) * soft;
    return smoothstep(w, w * .3, off) * 1.25 / sqrt(soft) + .20 * exp(-off / (w * 3.2));
}
fn lasers(q: vec2f, smoke: f32) -> vec3f {
    let k = part(4u);
    let b = beats();
    let s = since();
    let o = q - DESK;
    let r = length(o);
    let a = atan2(o.x, -o.y);
    let snap = smoothstep(0., .16, s);
    var v = 0.;
    if (k == 0u) {
        // A fan that opens and closes.
        let open = .55 + .75 * (.5 + .5 * sin(trip() * .55));
        for (var i = 0; i < 16; i++) {
            let x = (f32(i) + .5) / 8. - 1.;
            v += beam(q, DESK, x * open) * (.35 + .9 * f32((u32(i) + b) % 2u == 0u) * exp(-s * 1.2));
        }
    } else if (k == 1u) {
        // A sheet of light with the smoke rolling through it.
        let open = 1.0 + .22 * sin(trip() * .4);
        let inside = smoothstep(open, open - .03, abs(a));
        let z = log(max(r, 4.));
        let bend = noise(vec2f(a * 3. - trip() * .2, z * 2. - trip() * .5));
        let roll = fbm(vec2f(a * 9. + bend * 2.6, z * 4.5 - trip() * 1.1 + bend * 1.8));
        let veins = pow(1. - abs(2. * roll - 1.), 9.) * (.25 + .75 * smoothstep(.3, .7, bend));
        v = inside * (veins * .62 + .10 * roll * roll) * (.45 + .6 * pulse()) * smoothstep(0., 60., r);
        v += (beam(q, DESK, open) + beam(q, DESK, -open)) * 1.1;
    } else if (k == 2u) {
        // Scissors from the desk and from both towers.
        let m = f32(b % 4u) + snap;
        for (var i = 0; i < 5; i++) {
            let x = f32(i) * .085;
            let c = .95 * sin(m * 1.9 + trip() * .12);
            v += (beam(q, DESK, c + x - .17) + beam(q, DESK, -c - x + .17)) * .8;
            let t = .55 + .5 * cos(m * 1.57 + trip() * .10);
            v += (beam(q, vec2f(608., 530.), t + x * 1.4) + beam(q, vec2f(1063., 530.), -t - x * 1.4)) * .6;
        }
    } else {
        // Every beam is a note: low ones in the middle.
        for (var i = 0; i < 9; i++) {
            let x = f32(i) / 8.;
            let l = level(x * .95);
            let d = .06 + x * 1.22 + .04 * sin(trip() * .5);
            v += (beam(q, DESK, d) + beam(q, DESK, -d)) * (.04 + 1.35 * l * l);
        }
    }
    let far = .55 + .45 * exp(-r / 520.);
    let deep = LASER * v * far * (.30 + 1.15 * smoke) * mix(.10, 1.2, power());
    // Where the beams start.
    let core = 30. / (r * r * .05 + 14.) + .55 * exp(-r / 34.);
    return deep + (vec3f(.02, .75, .55) * exp(-r / 80.) * .20 + vec3f(.25, 1., .7) * core * .8) * (.12 + .5 * power() + .45 * pulse());
}
fn heads(q: vec2f, smoke: f32) -> vec3f {
    var off = array<vec4f, 4>(vec4f(512.5, 273.5, 166.5, 843.5), vec4f(355., 200.5, 121.5, 839.), vec4f(265., 156.5, 95., 839.), vec4f(132., 83., 0., 836.5));
    var up = array<f32, 4>(214., 331., 412., 465.);
    var size = array<f32, 4>(1., .70, .53, .42);
    let k = (beats() / 16u + 1u) % 3u;
    let b = beats();
    let s = since();
    let snap = smoothstep(0., .30, s);
    var c = vec3f(0.);
    for (var row = 0; row < 4; row++) {
        let z = size[row];
        if (q.y < up[row] - 60.) { continue; }
        for (var j = 0; j < 3; j++) {
            let x = off[row][j];
            if (x == 0.) { continue; }
            let f = f32(j); let n = f32(row);
            var a = 0.;
            if (k == 0u) { a = .10 + .48 * sin(trip() * .42 + n * .8 + f * .5); }
            else if (k == 1u) { a = (.62 - .30 * f) * (.35 + .65 * sin(trip() * .33 + n * .4)); }
            else { let u = f32((b + u32(row)) % 2u); a = mix(.42, -.32, mix(1. - u, u, snap)) * (1. - .2 * f); }
            let v = .25 + .8 * level(.10 + .22 * f + .06 * n);
            let tint = mix(BLUE, VIOLET, select(0., .85, (u32(j) + u32(row) + b / 8u) % 3u == 0u));
            for (var side = -1.; side < 2.; side += 2.) {
                let o = q - vec2f(off[row].w + side * x, up[row]);
                let d = vec2f(side * sin(a), cos(a));
                let along = dot(o, d);
                let across = o.x * d.y - o.y * d.x;
                let lens = exp(-dot(o, o) / (z * z * 34.));
                c += (tint * 1.6 + vec3f(.5, .55, .7)) * lens * v * 1.6;
                if (along > 0.) {
                    let w = z * 6. + along * .115;
                    let e = across / w;
                    c += tint * exp(-e * e * 1.6) * v * (.80 * exp(-along / (z * 215.)) + .45 * exp(-along / (z * 45.))) * (.16 + 1.05 * smoke);
                }
            }
        }
    }
    return c * mix(.40, 1.05, now());
}
fn blinders(q: vec2f, smoke: f32) -> vec3f {
    var off = array<vec4f, 4>(vec4f(411., 840., 189., 1.), vec4f(281., 840., 314., .70), vec4f(216., 839., 398., .54), vec4f(169., 837., 453., .42));
    var v = 0.;
    for (var row = 0; row < 4; row++) {
        let p = off[row];
        let on = white(f32(row));
        for (var i = -1; i < 2; i++) {
            let o = (q - vec2f(p.y + f32(i) * p.x, p.z)) / p.w;
            let box_ = max(abs(o.x) - 24., abs(o.y) - 8.5);
            let g = abs(fract(o / vec2f(6., 5.7)) - .5);
            v += smoothstep(1., -1., box_) * (.35 + .65 * smoothstep(.5, .3, max(g.x, g.y))) * on * 3.2;
            let r = length(o * vec2f(.75, 1.));
            v += on * (.60 * exp(-max(r - 8., 0.) / 15.) + .045 * exp(-r / 110.) * (.3 + smoke));
            v += on * .45 * exp(-abs(o.y) / 3. - abs(o.x) / 60.);
        }
    }
    return vec3f(.78, .88, 1.) * v;
}
fn fog(q: vec2f) -> f32 {
    let t = frame.time;
    let p = q * vec2f(.0042, .0066);
    let warp_ = noise(p * .8 + vec2f(t * .06, -t * .03));
    return smoothstep(.22, .82, fbm(p + vec2f(t * .055 + warp_ * .9, t * .03 - warp_ * .5)));
}
fn sign_paint() -> vec3f {
    var c = array<vec3f, 4>(vec3f(.16, 1., .01), vec3f(1., .22, .01), vec3f(.95, .75, .01), vec3f(1., .02, .42));
    let k = beats() / 32u;
    let f = select(1., smoothstep(0., .5, since()), beats() % 32u == 0u);
    return mix(c[(k + 3u) % 4u], c[k % 4u], f);
}
// Ultraviolet: the columns breathe with the bass, light runs through the painted signs.
fn ultraviolet(q: vec2f) -> vec3f {
    let c = pic(lit, q);
    let x = abs(q.x - 837.);
    let paint = clamp((c.g - c.b * .8) * 1.6, 0., 1.);
    let rest = vec3f(c.r, min(c.g, c.b * .6), c.b);
    let n = select(select(2., 1., x > 445.), 0., x > 620.);
    var v = .6;
    if (q.y > FOOT) { v = .45 + .55 * level(.1 + .2 * n) + .4 * pulse(); }
    else if (n == 0.) {
        let o = q - vec2f(select(1580., 100., q.x < 837.), 478.);
        let turn_ = atan2(o.y, o.x * select(-1., 1., q.x < 837.)) / TAU;
        v = .30 + 1.3 * pow(.5 + .5 * cos((length(o * vec2f(1.25, 1.)) / 62. - turn_ - trip() * .55) * TAU), 2.);
    } else if (n == 1.) {
        let o = q - vec2f(select(1351., 328., q.x < 837.), 511.);
        let a = abs(atan2(o.x, -o.y)) / PI;
        v = .30 + 1.3 * smoothstep(.02, -.02, length(o * vec2f(1.3, 1.)) / 90. - .22 - .85 * level(a));
    } else { v = .30 + 1.3 * pow(.5 + .5 * cos((q.y / 85. + trip() * .8) * TAU), 2.); }
    let wash = .42 + .35 * now() + .60 * level(.03 + .12 * n) + .25 * pulse();
    return rest * (1. - paint) * wash * 1.05 + sign_paint() * paint * v * .80;
}
// The cones of the loudspeakers move with the bass.
fn cone(q: vec2f) -> vec3f { // where to look in the picture, and how much of a cone this is
    let x = abs(q.x - 835.5);
    let c = vec2f(select(170., 289.5, x > 230.), select(607., 676., q.y > 641.));
    let o = vec2f(x, q.y) - c;
    let r = length(o);
    let push = (.5 * bass() + .6 * pulse()) * .17 * smoothstep(29., 17., r);
    let at = c + o * (1. - push);
    return vec3f(835.5 + at.x * sign(q.x - 835.5), at.y, smoothstep(30., 26., r));
}
@fragment fn draw(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let q = at.xy / frame.size * PIC;
    let what = textureSampleLevel(parts, linear, q / PIC, 0.).rgb;
    let wet = what.b;
    var look = q;
    var from_ = q;
    var speaker = 0.;
    let deep = max(q.y - FOOT, 0.);
    if (wet > .5) {
        soft = 6.;
        // The floor shows the light of the hall upside down, torn by ripples.
        let n = vec2f(q.x * .040 / (1. + deep * .006), q.y * .34 / (1. + deep * .010));
        let r1 = noise(n) - .5; let r2 = noise(n * vec2f(2.3, 1.7) + 31.) - .5;
        from_ = vec2f(q.x + (r1 + .5 * r2) * (8. + deep * .10), FOOT - deep * 2.35 + r2 * (14. + deep * .22));
    } else if (what.r > .3) { let c = cone(q); look = c.xy; speaker = c.z; }
    let smoke = fog(from_);
    let laser = lasers(from_, smoke);
    let head = heads(from_, smoke);
    let blind = blinders(from_, smoke);
    let light = laser + head + blind;
    let r = length(q - DESK);
    // What the lamps do to the walls, the steel and the concrete.
    let flash = .5 * white(0.) + .5 * white(2.);
    var wash = vec3f(.015, .035, .11) * (.5 + .7 * now()) + vec3f(.60, .72, 1.) * flash * .50;
    wash += LASER * .26 * exp(-r / 300.) * power() * (.4 + .8 * pulse()) + BLUE * .10 * (.4 + .6 * now());
    wash += head * .55 + laser * .10;
    var work = pic(dark, look);
    work *= smoothstep(-.02, .16, dot(work, vec3f(.33))) * mix(1., .45, what.g) * mix(.45, 1., smoothstep(120., 160., q.y));
    var c = work * wash;
    // The loudspeakers get a light of their own, so that one sees them work.
    c += work * what.r * (vec3f(.05, .30, .48) * (.5 + .7 * now()) + vec3f(.15, .75, .95) * speaker * bass() * 1.6);
    c += ultraviolet(q);
    if (wet > .5) {
        let shine = clamp(dot(work, vec3f(.33)) * 5., 0., 1.);
        let gloss = (.20 + .60 * noise(vec2f(q.x * .022, q.y * .20)) + .45 * shine) * smoothstep(0., 14., deep);
        c = mix(c, c * .75 + light * gloss * .85, wet);
        c += vec3f(.01, .03, .09) * exp(-deep / 40.) * smoke * now();
    } else {
        // Smoke in front of everything, thick near the ground.
        let low_ = exp(-abs(q.y - 690.) / 120.);
        // The beams end in front of the towers.
        c = c * (1. - .25 * smoke * low_) + light * (1. - .55 * what.r);
        c += (BLUE * .022 + vec3f(.001, .006, .010)) * smoke * smoke * (.35 + 1.2 * low_) * (.5 + now()) + LASER * smoke * .045 * exp(-r / 260.) * power();
        c += vec3f(.5, .6, .8) * smoke * flash * .018;
    }
    return vec4f(c * 1.1, 1.);
}
