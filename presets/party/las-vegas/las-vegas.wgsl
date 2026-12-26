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

// The lakeside promenade in Las Vegas, ready for the party. The place is two pictures, all lamps on and all lamps off.
// The fountains, the beams, the lights of the wheel, the paper and the reflections in lake and floor are computed.
@group(1) @binding(10) var lit: texture_2d<f32>;
@group(1) @binding(11) var dark: texture_2d<f32>;
@group(1) @binding(12) var parts: texture_2d<f32>; // open air behind the near things, floor, kind
@group(1) @binding(13) var bulbs: texture_2d<f32>; // number of the bulb, and its string
const PIC = vec2f(1672., 941.);
const GOLD = vec3f(1., .42, .07);
const WINE = vec3f(1., .66, .30);
const PINK = vec3f(1., .035, .42);
const BLUE = vec3f(.03, .16, 1.);
const LAKE = 461.; // the line of the jets
fn linear_of(c: vec3f) -> vec3f { return c * (c * (c * .305306 + .682171) + .012523); }
fn pic(t: texture_2d<f32>, q: vec2f) -> vec3f { return linear_of(textureSampleLevel(t, linear, q / PIC, 0.).rgb); }
fn hit(d: f32, fall: f32) -> f32 { return smoothstep(-.25, .25, d) * exp(-max(d, 0.) * fall); }
fn sparks(q: vec2f) -> vec3f { // glints of the cut glass
    var c = vec3f(0.);
    for (var i = 0; i < 2; i++) {
        let size = select(26., 17., i == 1);
        let id = floor(q / size);
        let h = hash(id + f32(i) * 31.);
        let at = (id + .25 + .5 * vec2f(hash(id + 3.), hash(id + 8.))) * size;
        let on = pow(max(sin(frame.time * (1.2 + 2.5 * h) + h * 60. + trip() * 1.5), 0.), 14.) * step(.45, h);
        let o = abs(q - at);
        let star = exp(-(o.x + o.y) * .55) * 1.4 + exp(-o.x * 1.4 - o.y * .16) * .8 + exp(-o.y * 1.4 - o.x * .16) * .8;
        let tint = mix(vec3f(1., .80, .50), .5 + .5 * cos(TAU * (h * 3. + vec3f(0., .33, .67))), .35);
        c += tint * star * on;
    }
    return c * (.35 + 1.1 * level(.8) + .5 * pulse());
}
fn paper(q: vec2f) -> vec4f {
    let t = frame.time;
    var c = vec4f(0.);
    for (var i = 0; i < 4; i++) {
        let f = f32(i);
        let size = 74. + 46. * f;
        var p = q + vec2f(18. * sin(t * .5 + f * 2. + q.y * .006), -t * (34. + 24. * f));
        p.x += f * 131.;
        let id = floor(p / size);
        let h = hash(id + f * 19.); let g = hash(id + f * 19. + 5.5);
        if (h > .04 + .26 * now()) { continue; }
        let o = p - (id + .28 + .44 * vec2f(g, hash(id + 2.2))) * size;
        let w = turn(o, g * 40. + t * (.7 + 1.6 * g) * select(-1., 1., g > .5));
        let flip = cos(t * (2. + 3.5 * h * 3.) + g * 50.);
        let half_ = vec2f(3.6 + 1.9 * f, (2.0 + 1.1 * f) * max(abs(flip), .12));
        let e = max(abs(w.x + w.y * .25) - half_.x, abs(w.y) - half_.y);
        let m = smoothstep(.8, -.6, e);
        let shine = .16 + .60 * abs(flip) + 1.6 * pow(max(flip, 0.), 10.);
        let color = mix(GOLD, WINE, pow(max(flip, 0.), 6.)) * shine * (.45 + .55 * now() + .35 * pulse());
        c = vec4f(mix(c.rgb, color, m), max(c.a, m));
    }
    return c;
}
fn hue(k: u32) -> vec3f { var c = array<vec3f, 4>(PINK, BLUE, GOLD, vec3f(.36, .03, 1.)); return c[k % 4u]; }
fn change(every: u32) -> f32 { return select(1., smoothstep(0., .6, since()), beats() % every == 0u); }
fn water_light(x: f32) -> vec3f { // the lamps under the water, other colors every sixteen beats
    let k = beats() / 16u;
    let a = mix(hue(k * 3u + 2u), hue(k * 3u + 5u), change(16u));
    let b = mix(hue(k + 1u), hue(k + 2u), change(16u));
    return mix(a, b, smoothstep(.25, .75, abs(x)));
}
// --- the fountains: drops that fly by gravity and drag. Up is up, places are pixels of the picture from the lake's line ---
struct Drop { move_: vec4f, life: vec4f, light: vec4f } // place and speed; age, kind (0 in a jet, 1 splash, 2 waiting); light
struct Jet { speed: f32, angle: f32, light: f32, open: f32, color: vec4f }
@group(1) @binding(20) var<storage, read_write> drops: array<Drop>;
@group(1) @binding(21) var<storage, read_write> jets: array<Jet, 73>;
@group(1) @binding(22) var<storage, read> drops_read: array<Drop>;
@group(1) @binding(23) var<storage, read> jets_read: array<Jet, 73>;
@group(1) @binding(24) var spray: texture_2d<f32>;
const DROPS = 262144u;
const TALL = 176000u; // drops of the 25 swinging jets
const LOW = 220000u;  // up to here, of the 41 low ones; the rest is for 7 that shoot
const GRAVITY = 300.;
fn pcg(v: u32) -> u32 { let s = v * 747796405u + 2891336453u; let w = ((s >> ((s >> 28u) + 4u)) ^ s) * 277803737u; return (w >> 22u) ^ w; }
var<private> seed: u32;
fn rnd() -> f32 { seed = pcg(seed); return f32(seed >> 8u) / 16777216.; }
fn gauss() -> vec2f { let r = sqrt(-2. * log(max(rnd(), 1e-6))); let a = rnd() * TAU; return r * vec2f(cos(a), sin(a)); }
fn jet_of(i: u32) -> u32 { if (i < TALL) { return (i % 13u) * 2u; } if (i < LOW) { return 25u + i % 41u; } return 66u + i % 7u; }
fn nozzle(k: u32) -> f32 {
    if (k < 25u) { return 836. + (f32(k) - 12.) * 20.6; }
    if (k < 66u) { return 836. + (f32(k) - 45.) * 23.2; }
    return 836. + (f32(k) - 69.) * 74.;
}
// What the pumps and the motors of the nozzles are asked to do. They need time to follow.
@compute @workgroup_size(1) fn listen() {
    let dt = min(frame.motion.x, .05);
    let t = frame.time;
    let s = since();
    let b = beats();
    let k = part(4u);
    let force = .62 + .40 * now();
    for (var n = 0u; n < 73u; n++) {
        var j = jets[n];
        var high = 0.; var angle = 0.; var open = 1.; var up = 7.; var down = 3.5; var lamp = 0.;
        if (n < 25u) {
            let i = f32(n) - 12.;
            let a = abs(i) / 12.;
            let l = level(a * .85);
            if (k == 0u) { high = .20 + .90 * l; angle = .020 * i / 12.; }
            else if (k == 1u) { high = .62 + .22 * sin(t * .9 - i * .30) + .15 * bass(); angle = .30 * sin(t * 1.25 + i * .24); }
            else if (k == 2u) {
                // Every beat throws one lot of water up.
                let mine = (n / 2u + b) % 2u == 0u;
                high = select(.20, 1.0, mine && s < .20); up = 45.; down = 22.;
            } else { high = .70 + .25 * bass(); angle = i / 12. * (.10 + .36 * (.5 - .5 * cos(t * .75))); }
            high *= 258. * (1. - .42 * a * a) * force;
            lamp = select(0., .5 + .6 * l + .4 * pulse(), n % 2u == 0u);
        } else if (n < 66u) {
            let i = f32(n) - 45.;
            let a = abs(i) / 20.;
            let side = select(-1., 1., n % 2u == 0u);
            high = (34. + 46. * level(.12 + .6 * a) + 10. * sin(t * .8 + i * .5)) * force;
            angle = side * (.44 + .10 * sin(t * .55));
            lamp = .45 + .45 * level(.12 + .6 * a) + .2 * pulse();
        } else {
            // Shots straight up, from the middle outwards.
            let i = abs(f32(n) - 69.);
            let turn_ = b % 8u;
            open = select(0., 1., turn_ == u32(i) && s < .17 && now() > .38);
            high = (290. - 22. * i) * (.75 + .3 * now()); up = 200.; down = 200.;
            lamp = open;
        }
        let want = sqrt(2. * GRAVITY * high);
        j.speed += (want - j.speed) * (1. - exp(-dt * select(down, up, want > j.speed)));
        j.angle += (angle - j.angle) * (1. - exp(-dt * 3.));
        j.light += (lamp - j.light) * (1. - exp(-dt * select(4., 14., lamp > j.light)));
        j.open = open;
        let c = water_light((nozzle(n) - 836.) / 470.);
        j.color = vec4f(mix(vec3f(1., .86, .70), c * 1.9, .62) * (.55 + .5 * now()), 1.);
        jets[n] = j;
    }
}
// Light of the lamps under the water at a place in the air: strong and narrow at the nozzle, wide and weak above.
fn lamps(p: vec2f) -> vec3f {
    var sum = vec3f(0.);
    let y = max(p.y, 0.);
    let mid = i32(round((p.x - 836.) / 20.6)) + 12;
    for (var k = max(mid - 3, 0); k <= min(mid + 3, 24); k++) {
        let x = p.x - nozzle(u32(k)); let w = 6. + .10 * y;
        sum += jets[k].color.rgb * jets[k].light * (exp(-x * x / (w * w)) * 1.7 + .07) / (.30 + y / 80.);
    }
    if (y < 150.) {
        let m = i32(round((p.x - 836.) / 23.2)) + 45;
        for (var k = max(m - 2, 25); k <= min(m + 2, 65); k++) {
            let x = p.x - nozzle(u32(k)); let w = 9. + .22 * y;
            sum += jets[k].color.rgb * jets[k].light * exp(-x * x / (w * w)) * smoothstep(150., 60., y) / (.42 + y / 45.);
        }
    }
    return sum;
}
@compute @workgroup_size(64) fn fly(@builtin(global_invocation_id) id: vec3u) {
    let i = id.x;
    let dt = min(frame.motion.x, .04);
    if (i >= DROPS || dt <= 0.) { return; }
    seed = pcg(i ^ (bitcast<u32>(frame.time) * 31u));
    var d = drops[i];
    let k = jet_of(i);
    let j = jets[k];
    if (d.life.x == 0. && d.life.y == 0.) { d.life = vec4f(-rnd() * 2.6, 2., 0., 0.); }
    if (d.life.y == 2.) {
        d.life.x += dt;
        if (d.life.x < 0.) { drops[i] = d; return; }
        if (j.open < .5) { d.life.x = -rnd() * .16; drops[i] = d; return; }
        // Water leaves in lumps, faster in the middle of the stream.
        let part_ = rnd() * dt;
        let lump = .955 + .075 * noise(vec2f(frame.time * 13., f32(k) * 7.3)) + .015 * rnd();
        let across = gauss();
        let v = j.speed * lump * (1.07 - .035 * dot(across, across) * .5);
        let a = j.angle + across.x * .0085 + across.y * .003;
        d.move_ = vec4f(nozzle(k) + across.x * .9, 0., sin(a) * v, cos(a) * v);
        d.move_ = vec4f(d.move_.xy + d.move_.zw * part_, d.move_.zw);
        d.life = vec4f(part_, 0., 0., 0.);
    } else {
        // Small drops are held back by the air, and hang in it.
        let own = f32(pcg(i * 7u) >> 16u) / 65536.;
        let hold = mix(.00018, .0042, own * own * own * own) * select(1., 2., d.life.y == 1.);
        let rel = d.move_.zw - vec2f(5. * sin(frame.time * .21) + 7. * (noise(vec2f(d.move_.x * .02, d.move_.y * .02 - frame.time * .5)) - .5), 0.);
        var v = d.move_.zw - (hold * length(rel) * rel + vec2f(0., GRAVITY)) * dt;
        v += gauss() * (5. + 16. * own) * sqrt(dt);
        d.move_ = vec4f(d.move_.xy + v * dt, v);
        d.life.x += dt;
        if (d.move_.y < 0. && v.y < 0.) {
            if (d.life.y == 0. && rnd() < .30) {
                let hit_ = -v.y;
                d.move_ = vec4f(d.move_.x, .3, gauss().x * hit_ * .10, hit_ * (.08 + .22 * rnd() * rnd()));
                d.life.y = 1.;
            } else { d.life = vec4f(-max(.02, 2.75 - d.life.x) * (.6 + .8 * rnd()), 2., 0., 0.); }
        }
    }
    d.light = vec4f(lamps(d.move_.xy), 0.);
    drops[i] = d;
}
struct Seen { @builtin(position) pos: vec4f, @location(0) local: vec2f, @location(1) len: f32, @location(2) light: vec4f }
@vertex fn drop_vertex(@builtin(vertex_index) v: u32, @builtin(instance_index) i: u32) -> Seen {
    var quad = array<u32, 6>(0u, 1u, 2u, 2u, 1u, 3u);
    let n = quad[v];
    var out: Seen;
    out.pos = vec4f(2., 2., 0., 1.);
    let d = drops_read[i];
    if (d.life.y == 2.) { return out; }
    let scale = frame.size.y / PIC.y;
    let own = pcg(i * 13u + 5u);
    let r1 = f32(own & 1023u) / 1023.; let r2 = f32((own >> 10u) & 1023u) / 1023.;
    let corner = vec2f(select(-1., 1., (n & 1u) == 1u), select(-1., 1., n >= 2u));
    let to = vec2f(frame.size.x / PIC.x, scale);
    let p = vec2f(d.move_.x, LAKE - d.move_.y) * to;
    if (i % 40u == 0u) {
        // One in forty is a puff of fine spray.
        let r = (3. + 9. * min(d.life.x, 2.2)) * scale;
        let at = p + corner * r * 2.;
        out.pos = vec4f((at / frame.size * 2. - 1.) * vec2f(1., -1.), 0., 1.);
        out.local = corner * 2.; out.len = 0.;
        out.light = vec4f(d.light.rgb * .55, .5) * .030 * smoothstep(.1, .8, d.life.x);
        return out;
    }
    // The shutter stays open for a seventieth of a second.
    let q = p - vec2f(d.move_.z, -d.move_.w) * to * min(.014, d.life.x);
    let along = p - q; let len = length(along);
    let axis = select(vec2f(0., 1.), along / max(len, 1e-4), len > 1e-3);
    let whole = exp(-d.life.x * 4.) * select(1., 0., d.life.y == 1.);
    let real = mix(.34, 1.0, r1 * r1 * r1) * (1. + .5 * whole) * scale;
    let px = max(real, .60);
    let pad = px * 1.7 + .5;
    let local = vec2f(corner.x * pad, select(-pad, len + pad, corner.y > 0.));
    let at = q + axis * local.y + vec2f(axis.y, -axis.x) * local.x;
    out.pos = vec4f((at / frame.size * 2. - 1.) * vec2f(1., -1.), 0., 1.);
    out.local = local / px; out.len = len / px;
    let spread = real * real / (px * (px + .64 * len)) * mix(.21, 1., smoothstep(-70., 50., d.move_.w));
    let glint = .55 + 6. * pow(max(sin(d.life.x * mix(12., 60., r2) + r1 * 60.), 0.), 20.) * r2 * r2;
    out.light = vec4f(d.light.rgb * glint * 1.15 + vec3f(.05, .04, .03), .34) * spread;
    return out;
}
@fragment fn drop_light(s: Seen) -> @location(0) vec4f {
    let y = s.local.y - clamp(s.local.y, 0., s.len);
    return s.light * exp(-1.4 * (s.local.x * s.local.x + y * y));
}
fn water_at(q: vec2f) -> vec4f {
    let w = textureSampleLevel(spray, linear, q / PIC, 0.);
    let c = w.rgb * .62;
    let most = max(c.r, max(c.g, c.b));
    // Dense water turns white, as in a photograph.
    return vec4f(mix(c, vec3f(most), smoothstep(.5, 2.6, most) * .55) / (1. + .42 * most), w.a);
}
// Torn and drawn out, as in moving water or polished stone.
fn mirrored(q: vec2f, soft: f32) -> vec3f {
    var c = vec3f(0.);
    for (var i = -3; i <= 3; i++) { c += water_at(q + vec2f(f32((i * 5) % 4) * .28, f32(i)) * soft).rgb * (4. - abs(f32(i))); }
    return c / 16.;
}
// The lamps seen in the lake, right under the jets.
fn lake_light(q: vec2f) -> vec3f {
    let deep = max(q.y - LAKE, 0.);
    let t = frame.time;
    var c = vec3f(0.);
    let wave_ = noise(vec2f(q.x * .06 + t * .5, q.y * .9 - t * 1.6));
    let x0 = q.x + (wave_ - .5) * (2. + deep * .5);
    let m = i32(round((x0 - 836.) / 23.2)) + 45;
    for (var k = max(m - 3, 25); k <= min(m + 3, 65); k++) {
        let x = x0 - nozzle(u32(k));
        c += jets_read[k].color.rgb * jets_read[k].light * (exp(-x * x / 22. - deep * deep / 7.) * .5 + exp(-x * x / (60. + deep * 8.)) * exp(-deep / 15.) * .22);
    }
    let a = i32(round((x0 - 836.) / 20.6)) + 12;
    for (var k = max(a - 3, 0); k <= min(a + 3, 24); k++) {
        let x = x0 - nozzle(u32(k));
        c += jets_read[k].color.rgb * jets_read[k].light * (exp(-x * x / 60. - (deep - 3.) * (deep - 3.) / 14.) * 3.6 + exp(-x * x / (70. + deep * 5.)) * exp(-deep / 26.) * 1.9);
    }
    return c * (.12 + 1.7 * smoothstep(.25, .8, wave_));
}
fn haze(q: vec2f) -> vec3f { // light that hangs in the finest spray
    let up = LAKE - q.y;
    if (up < 0. || up > 200.) { return vec3f(0.); }
    let m = fbm(vec2f(q.x * .010 + frame.time * .05, up * .018 - frame.time * .10));
    let side = smoothstep(350., 480., q.x) * smoothstep(1330., 1200., q.x);
    return water_light((q.x - 836.) / 470.) * exp(-up / (16. + 26. * now())) * smoothstep(.2, .75, m) * smoothstep(200., 90., up) * side * (.05 + .09 * now());
}
// --- light beams from the four lamps beside the desk, and two gold ones from the far shore ---
fn beams(q: vec2f) -> vec3f {
    var from_ = array<f32, 6>(525., 607., 1074., 1152., 700., 972.);
    let k = (beats() / 16u + 1u) % 3u;
    let s = since();
    let b = beats();
    let snap = smoothstep(0., .28, s);
    let smoke = .15 + 1.15 * fbm(q * vec2f(.006, .008) + vec2f(frame.time * .06, frame.time * .05));
    var c = vec3f(0.);
    for (var i = 0; i < 6; i++) {
        let side = select(1., -1., i == 0 || i == 1 || i == 4);
        let far = i > 3;
        let inner = i == 1 || i == 2;
        let o = q - vec2f(from_[i], select(556., 452., far));
        if (o.y > 0.) { continue; }
        var a = 0.;
        let f = select(0., 1., inner);
        if (far) { a = side * (.10 + .20 * sin(trip() * .22)); }
        else if (k == 0u) { a = side * (.32 - .14 * f + .30 * sin(trip() * .36 + f * 1.1)); }
        else if (k == 1u) { a = side * mix(select(.55, -.25, (b + u32(f)) % 2u == 0u), select(-.25, .55, (b + u32(f)) % 2u == 0u), snap); }
        else { a = .55 * sin(trip() * .42 + f32(i) * .9); }
        let d = vec2f(sin(a), -cos(a));
        let along = dot(o, d);
        let across = o.x * d.y - o.y * d.x;
        let w = select(3., 4.5, far) + along * .048;
        let e = across / w;
        let v = select(.40 + .65 * level(.08 + .25 * f), .30 + .3 * now(), far) + .30 * pulse();
        let color = select(mix(hue(b / 8u + u32(f) + 3u), hue(b / 8u + u32(f)), change(8u)), GOLD, far);
        c += color * (.45 * exp(-e * e * 1.4) + .55 * exp(-e * e * 7.)) * v * exp(-along / 250.) * smoothstep(0., 14., along);
        if (!far) { c += (color + .25) * exp(-dot(o, o) / 60.) * v * 1.6; }
    }
    return c * smoke * mix(.35, 1.05, now());
}
// Six colored spots walk over the floor.
fn spots(q: vec2f) -> vec3f {
    let z = 330. / max(q.y - 455., 40.);
    let p = vec2f((q.x - 836.) / 420. * z, z);
    var c = vec3f(0.);
    for (var i = 0; i < 6; i++) {
        let f = f32(i);
        let at = vec2f(1.15 * sin(trip() * .33 + f * 1.9), 1.25 + .72 * cos(trip() * .27 + f * 2.6));
        let d = length((p - at) * vec2f(1., .85)) / .30;
        c += mix(hue(beats() / 8u + u32(i) + 3u), hue(beats() / 8u + u32(i)), change(8u)) * smoothstep(1., .35, d) * (.35 + .75 * level(f * .14));
    }
    return c * (.35 + .75 * now());
}
fn wheel(q: vec2f, on: vec3f) -> vec3f { // the light of the big wheel, always turning
    let o = q - vec2f(492., 326.);
    let r = length(o * vec2f(1., .853));
    if (r > 82.) { return vec3f(0.); }
    let a = atan2(o.y, o.x) / TAU;
    let k = beats() / 8u;
    let color = mix(hue(k + 2u), hue(k + 3u), change(8u));
    let run = .35 + .9 * pow(.5 + .5 * cos((a * 3. - trip() * .22) * TAU), 2.);
    let spoke = abs(fract(a * 16. - trip() * .30) - .5) / 16. * TAU * r;
    let l = level(fract(a + .25) * .9);
    let inside = step(r, 62.);
    var c = color * smoothstep(1.6, .4, spoke) * inside * smoothstep(8., 20., r) * smoothstep(20. + 46. * l, 14. + 40. * l, r) * .45;
    c += color * smoothstep(2.4, .6, abs(r - 63.)) * run * 1.2;
    return c * (.45 + .6 * now());
}
fn globe(q: vec2f) -> f32 { let o = min(length(q - vec2f(405., 342.)), length(q - vec2f(1273.5, 342.))); return o; }
// Everything but floor and air.
fn place_(q: vec2f) -> vec3f {
    let on = pic(lit, q);
    let off = pic(dark, q);
    let more = max(on - off * .3, vec3f(0.));
    let at = vec2i(clamp(q, vec2f(0.), PIC - 1.));
    let kind = u32(textureLoad(parts, at, 0).b * 255. / 40. + .5);
    let bulb = textureLoad(bulbs, at, 0).rg * 255.;
    let x = abs(q.x - 836.);
    let t = frame.time;
    let s = since();
    let b = beats();
    var v = .30 + .40 * now() + .24 * pulse();
    var add = vec3f(0.);
    if (bulb.y > 40.) {
        // Bulbs: notes, a chase, or every other one.
        let n = floor(bulb.x / 4. + .5);
        let first = bulb.y < 120.;
        let k = (b / 16u) % 3u;
        if (k == 0u) { v = .30 + 1.15 * level(clamp(x / 700., 0., 1.) * .85); }
        else if (k == 1u) { v = .25 + 1.2 * pow(.5 + .5 * cos((n / 5. - trip() * select(.9, -.9, first)) * TAU), 2.); }
        else { v = .30 + 1.1 * select(0., exp(-s * 1.5), (u32(n) + b) % 2u == 0u) + .15 * pulse(); }
        v *= .55 + .6 * now();
    } else if (kind == 1u) {
        if (q.x > 1138. && q.x < 1242. && q.y < 406.) {
            // The tower fills with light, and glitters.
            let h = (405. - q.y) / 248.;
            v = .30 + .30 * now() + .85 * smoothstep(.08, -.08, h - level(.05) * 1.05);
            let id = floor(q / 5.); let g = hash(id + floor(t * 9.) * .37);
            let dot_ = exp(-dot(fract(q / 5.) - .5, fract(q / 5.) - .5) * 26.);
            add += vec3f(1., .92, .8) * dot_ * step(.90, g) * smoothstep(.02, .12, on.r) * (.3 + 2.2 * pulse()) * now();
        } else if (q.x > 1395. && q.x < 1485. && q.y > 295. && q.y < 380.) { v = .40 + 1.0 * level(.3) + .3 * pulse(); }
        else if (q.x > 424. && q.x < 562. && q.y > 245.) { v = .10; }
        else {
            // Windows go on and off with the notes.
            let id = floor(q / vec2f(9., 11.));
            v = .45 + .25 * now() + .55 * level(hash(id)) * step(.4, hash(id + 7.));
        }
    } else if (kind == 3u) {
        let palm = q.y < 470. && (x > 560.) && on.r > .25;
        if (globe(q) < 25.) { v = .55 + .35 * now() + .45 * pulse(); }
        else if (x < 146. && q.y > 516. && q.y < 612.) {
            // The front of the desk shows the spectrum in gold.
            let h = (608. - q.y) / 88.;
            let l = level(floor(x / 9.5) / 15. * .9);
            v = .28 + 1.35 * smoothstep(.06, -.05, h - l) + .2 * pulse();
        } else if (x > 640. && x < 745. && q.y > 418. && q.y < 536.) {
            let row = (q.y - 418.) / 115.;
            v = .50 + .3 * now() + 1.0 * hit(s * 3.6 - row * 1.1, 2.2);
            add += sparks(q * 1.35) * smoothstep(.12, .5, on.r) * .8;
        } else if (palm) {
            // Little lamps climb up the trunks.
            let id = floor(q / 8.);
            v = .35 + .35 * now() + .9 * pow(.5 + .5 * cos((q.y / 95. + trip() * .55) * TAU), 3.) + .4 * (hash(id + floor(t * 3.)) - .5);
        } else if (q.y > 540.) {
            v = .50 + .35 * now() + .25 * pulse() + .10 * (noise(vec2f(t * 6., floor(q.x / 40.))) - .5);
        }
    }
    let warm = more * v * 1.15;
    // The colored lamps reach the near things too.
    let wash = off * (vec3f(.10, .10, .14) + (hue(b / 8u) * change(8u) + hue(b / 8u + 1u)) * .55 * exp(-x / 420.) * smoothstep(380., 600., q.y) * (.3 + .7 * now() + .5 * pulse()));
    return wash + warm + add + select(vec3f(0.), wheel(q, on), q.x > 405. && q.x < 580. && q.y > 235. && q.y < 412. && globe(q) > 24.);
}
@fragment fn draw(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let q = at.xy / frame.size * PIC;
    let t = frame.time;
    let what = textureSampleLevel(parts, linear, q / PIC, 0.);
    var c = vec3f(0.);
    if (what.g > .5) {
        // Polished stone: warm lights as they are, water and beams upside down in it.
        let on = pic(lit, q);
        let off = pic(dark, q);
        let deep = q.y - 600.;
        let n = vec2f(q.x * .035 / (1. + deep * .004), q.y * .30 / (1. + deep * .008));
        let torn = noise(n) - .5;
        let fine = noise(n * vec2f(2.4, 1.8) + 9.) - .5;
        let gloss = (.35 + .65 * noise(vec2f(q.x * .018, q.y * .10) + 3.)) * smoothstep(-4., 26., deep);
        let look = vec2f(836. + (q.x - 836.) * (1. - deep * .0004) + (torn + .5 * fine) * (3. + deep * .030), 452. - deep * .82 + fine * (10. + deep * .16));
        let x = abs(q.x - 836.);
        c = off * .12 + max(on - off * .3, vec3f(0.)) * (.18 + .30 * now() + .24 * pulse()) * (.55 + 1.3 * smoothstep(.05, .45, on.r));
        let grain = .55 + 5. * dot(off, vec3f(.33));
        c += mirrored(look, 2.2 + deep * .035) * gloss * .62 * smoothstep(560., 400., x);
        c += off * spots(q) * 6.5 + spots(q) * gloss * .035;
        // Streaks under the four lamps.
        let b = beats() / 8u;
        let r = abs(vec2f(x - 229. - 82. * step(270., x), 0.).x) + torn * 10.;
        let color = mix(hue(b + 3u + select(1u, 0u, x > 270.)), hue(b + select(1u, 0u, x > 270.)), change(8u));
        c += color * exp(-r * r / (110. + deep * 1.3)) * exp(-deep / 190.) * gloss * grain * (.18 + .30 * now() + .40 * pulse());
    } else {
        let lake = what.b * 255. / 40.;
        c = place_(q);
        if (what.r > .01) {
            var w: vec4f;
            if (q.y > LAKE + .5) {
                let deep = q.y - LAKE;
                let n = noise(vec2f(q.x * .05, q.y * .55 - t * 1.2)) - .5;
                let look = vec2f(q.x + n * (4. + deep * .30), LAKE - deep * 2.4 + (noise(vec2f(q.x * .11 + 7., q.y * .8 + t)) - .5) * 12.);
                w = vec4f(mirrored(look, 1.6 + deep * .05) * (.45 + .5 * noise(vec2f(q.x * .04 + t * .3, q.y * .7 - t))) + lake_light(q), 0.);
            } else { w = water_at(q); w = vec4f(w.rgb + haze(q), min(w.a, .92)); }
            c = mix(c, c * (1. - w.a) + w.rgb, what.r);
        }
        let ray = beams(q);
        c += ray * mix(.45, 1., what.r);
        // Halo of the globes.
        c += WINE * exp(-max(globe(q) - 21., 0.) / 16.) * .16 * (.5 + .5 * now() + .6 * pulse()) * step(21., globe(q));
    }
    let p = paper(q);
    c = mix(c, p.rgb, p.a);
    return vec4f(c * 1.1, 1.);
}
