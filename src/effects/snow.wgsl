// Snow: small flakes far away, sharp ones in the middle, large ones out of focus close
// by. It settles on the upper edges of the layers.
fn crystal(d: vec2f, size: f32, kind: f32) -> f32 {
    let l = length(d) / size;
    if l > 1.05 { return 0.; }
    let a = atan2(d.y, d.x) / (TAU / 6.);
    let s = (fract(a + .5) - .5) * TAU / 6.;
    let q = vec2f(cos(s), abs(sin(s))) * l;
    let w = .045;
    var line = smoothstep(w, w * .3, q.y) * step(q.x, 1.);
    for (var i = 0; i < 4; i++) {
        let at = .24 + .20 * f32(i);
        let v = q - vec2f(at, 0.);
        let along = dot(v, vec2f(.5, .866));
        let off = abs(dot(v, vec2f(.866, -.5)));
        let long = (.34 - .30 * abs(at - .35 - .3 * kind)) * (1.1 - .5 * at);
        line = max(line, smoothstep(w * .9, w * .25, off) * step(0., along) * step(along, long));
    }
    return max(line, smoothstep(.15, .10, l) * .8);
}
const FLAKES: f32 = 600.;
// One flake on its way down, again and again, each time somewhere else.
fn sprite(i: u32) -> Sprite {
    let own_id = vec2f(f32(i % 251u), f32(i / 251u));
    let h = hash3(own_id + .5);
    // From far and small to close and out of focus: mostly small ones.
    let z = pow(h.x, 1.5);
    let t = fx.time;
    // Beyond the borders, so that none appears out of nothing.
    let pad = .04 * max(fx.scale, 1.);
    let high = 1. + 2. * pad;
    let speed = mix(.060, .30, pow(z, 1.3)) * (.9 + .2 * h.z);
    let turns = t * speed / high + h.y;
    let r = hash3(own_id * 1.3 + floor(turns) * 5.3 + 31.);
    let k = fract(r.yzx * 7.31 + h.zxy);
    let fallen = fract(turns) * high;
    // Straight down; only `wind` carries them sideways.
    let drift = .8 * fx.wind;
    let across = frame.size.x / frame.size.y + 2. * pad + abs(drift);
    var at = vec2f((r.y - .5) * across + drift * (fallen - .5), 1. + pad - fallen);
    // A light flutter around its own path, much slower than the fall.
    at.x += sin(t * (.5 + .6 * r.z) + k.z * TAU) * .006 * (.4 + z);
    // Never smaller than a pixel, or it would come and go. One much smaller gets dimmer.
    let pixel = 1. / frame.size.y;
    let real = mix(.0017, .0105, z * z) * fx.scale * (.75 + .5 * k.y);
    let own = max(real, pixel);
    let dim = min(1.5 * real / own, 1.);
    if z > .40 && z < .75 && k.z < .30 * fx.crystals {
        let reach = own * 1.8;
        return Sprite(at, vec2f(0., reach), reach, vec4f(1.05, t * (r.x - .5) * .9 + r.y * TAU, .55, 0.), vec4f(0., 0., r.y, 1.));
    }
    // The last ones fade as the number changes with the music.
    let here = clamp((FLAKES * fx.flakes - f32(i)) / 60., 0., 1.);
    let light = mix(.60, 1., smoothstep(0., .35, z)) * mix(1., .28, smoothstep(.55, 1., z)) * (.6 + .5 * r.z) * here * dim * dim;
    // Softer the further it is from the focus.
    let soft = clamp(max(.45 + .9 * abs(z - .38), pixel * 1.6 / own), 0., 1.25);
    let reach = (1. + soft * .35) * 1.22;
    return Sprite(at, vec2f(0., own * reach), own * reach, vec4f(reach, soft, light, 0.), vec4f(.86 + .28 * r.x, .86 + .28 * k.z, 0., 0.));
}
fn sprite_light(c: vec2f, uv: vec2f, a: vec4f, b: vec4f) -> vec4f {
    let d = c * a.x;
    var light = a.z;
    if b.w > 0. {
        let e = vec2f(d.x * cos(a.y) - d.y * sin(a.y), d.x * sin(a.y) + d.y * cos(a.y));
        light *= crystal(e, 1., b.z);
    } else {
        // Not quite round.
        light *= smoothstep(1. + a.y * .35, 1. - a.y, length(d * b.xy));
    }
    return vec4f(fx.tint.rgb * light * fx.intensity, 0.);
}
// Snow on top of the layers: how deep this place lies in it, 0 none to 1 all the way
// in, and which way that grows.
fn settled(uv: vec2f) -> vec3f {
    let p = place(uv);
    let lumps = .85 + .42 * noise(vec2f(p.x * 5., 1.)) + .16 * noise(vec2f(p.x * 19., 5.));
    let deep = .034 * fx.depth * lumps;
    if deep <= .0002 { return vec3f(0.); }
    // Far from any upper edge there is nothing to look for.
    let within_layer = media(uv) > .5;
    var same = 0;
    for (var i = -1; i <= 1; i++) {
        let side = uv + vec2f(f32(i) * deep * .85 * squash().x, 0.);
        for (var j = 1; j <= 4; j++) {
            same += i32((media(side + vec2f(0., deep * f32(j) * select(.25, -.13, within_layer))) > .5) == within_layer);
        }
    }
    if same == 12 { return vec3f(0.); }
    var sum = vec2f(0.);
    var lean = 0.;
    var total = vec2f(0.);
    // Many columns, so that a thin letter leaves no trace of each.
    for (var i = -12; i <= 12; i++) {
        let x = f32(i) / 12.;
        let w = exp(-1.3 * x * x);
        let side = uv + vec2f(x * deep * .85 * squash().x, 0.);
        // Above an edge, look down for what carries it; below one, look up for the air.
        let inside = media(side) > .5;
        let reach = deep * select(1., -(.30 + .22 * noise(vec2f(p.x * 17., 9.))), inside);
        var hit = 9.;
        for (var j = 1; j <= 6; j++) {
            if (media(side + vec2f(0., reach * f32(j) / 6.)) > .5) != inside { hit = f32(j) / 6.; break; }
        }
        total += vec2f(w, w * x * x);
        if hit > 2. { continue; }
        var lo = hit - 1. / 6.;
        for (var j = 0; j < 4; j++) {
            let mid = (lo + hit) * .5;
            if (media(side + vec2f(0., reach * mid)) > .5) != inside { hit = mid; } else { lo = mid; }
        }
        sum += vec2f(1. - hit, 1. / reach) * w;
        lean += (1. - hit) * w * x;
    }
    return vec3f(sum.x / total.x, vec2f(lean / total.y / (deep * .85), sum.y / total.x) * .0016);
}
// Light goes into snow and comes out elsewhere: no hard shadows, blue where it is thick.
fn shade(n: vec3f, p: vec2f, deep: f32) -> vec3f {
    let key = normalize(vec3f(-.38, -.80, .46));
    let wrap = clamp(dot(n, key) * .55 + .45, 0., 1.);
    let grain = 1. + .07 * noise(p * 210.) + .06 * noise(p * 95.);
    return mix(vec3f(.20, .30, .50), vec3f(1., .99, .97), wrap * wrap * (3. - 2. * wrap)) * grain * mix(.74, 1., deep);
}
fn glitter(uv: vec2f) -> f32 {
    let k = hash3(floor(uv * frame.size / 2.));
    return step(.994, k.x) * pow(.5 + .5 * sin(fx.time * (.8 + 1.6 * k.y) + k.z * TAU), 14.) * 1.5 * fx.sparkle;
}
fn drifts(uv: vec2f, p: vec2f) -> vec4f {
    // The nearer one in front.
    var color = vec3f(0.);
    var bank = 0.;
    for (var i = 0; i < 2; i++) {
        let k = f32(i);
        let q = p.x * (1.3 + .5 * k) + k * 4.7;
        let top = fx.ground * (.115 - .050 * k) * (1. + .55 * noise(vec2f(q, 3.)) + .12 * noise(vec2f(q * 3.7, 8.)));
        let under = top - p.y;
        let slope = fx.ground * .06 * (noise(vec2f(q + .08, 3.)) - noise(vec2f(q - .08, 3.))) / .16;
        let cover = smoothstep(-.0035, .0035, under + .0016 * noise(p * 70.));
        let roll = exp(-max(under, 0.) / .030);
        let n = normalize(vec3f(-slope * 3., -.25 - 1.1 * roll, .75) + vec3f(curl(p * vec2f(14., 34.)) * .020, 0.));
        let white = shade(n, p, 1.) * mix(vec3f(.16, .24, .42), vec3f(.50, .62, .86), .30 * k + .70 * roll) ;
        color = mix(color, white * fx.tint.rgb, cover);
        bank = max(bank, cover);
    }
    return vec4f(color * bank, bank);
}
// Everything that lies still: drifts, frost and the snow on the layers. Drawn once.
fn effect_still(uv: vec2f) -> vec4f {
    let p = place(uv);
    let m = media(uv);
    var color = vec3f(0.);
    var a = 0.;
    if m < 1. && fx.ground > .001 && p.y < .22 * fx.ground {
        let d = drifts(uv, p) * (1. - m);
        color = d.rgb;
        a = d.a;
    }
    if m > 0. && fx.frost > 0. {
        // Frost grows inwards from the border.
        var open = 0.;
        for (var i = 0; i < 12; i++) { open += (1. - media(uv + spot(i, 12) * squash() * .030)) / 12.; }
        let ice = fbm(p * 30. + curl(p * 12.) * .25) + .25 * noise(p * 80.) + .2 * (hash1(floor(uv * frame.size)) - .5);
        let frost = m * smoothstep(.25, 1.15, open * 1.7 + ice * .55 + fx.frost * .35) * fx.frost * .8;
        color = color * (1. - frost) + vec3f(.62, .74, .90) * frost * fx.tint.rgb;
        a += (1. - a) * frost;
    }
    let h = settled(uv);
    if h.x > .001 {
        let s = h.x + .030 * noise(p * 60.);
        let cover = smoothstep(.22, .32, s);
        // The pile darkens what it lies on.
        let under = .45 * m * smoothstep(0., .3, h.x);
        color *= 1. - under;
        a += (1. - a) * under;
        // Steep at its border, flat in the middle.
        let round = 1. - smoothstep(.25, .95, s);
        let n = normalize(vec3f(-h.yz * 6.5 * (.35 + round), 1.) + vec3f(curl(p * 24.) * .030 + curl(p * 70.) * .014, 0.));
        color = mix(color, shade(n, p, smoothstep(.22, .60, s)) * .86 * fx.tint.rgb, cover);
        a += (1. - a) * cover;
    }
    return vec4f(color, a);
}
fn effect(uv: vec2f) -> vec4f {
    let lying = still(uv);
    var light = vec3f(0.);
    // Only where the snow is thick, not on frost.
    if lying.a > .9 { light = fx.tint.rgb * glitter(uv) * smoothstep(.9, 1., lying.a); }
    return vec4f((lying.rgb + light) * fx.intensity, lying.a);
}
