// Rain on a pane of glass in front of a layer. effect_state() keeps the water as a height map, so drops flow into
// each other and into their trails; effect() bends the picture through its slopes.
// State: r height of the water in screen heights, g how freshly a running drop wiped
// the glass, b and a the small and the large drops that cling to it. Those grow for half a
// minute, so each place works them out again only now and then. Every frame does half of the
// glass, in blocks like a chessboard: the sign of a tells whose turn it is.
fn cap(d: vec2f, r: f32) -> f32 {
    return r * .72 * pow(max(1. - dot(d, d) / max(r * r, 1e-9), 0.), .62);
}
fn join(a: f32, b: f32, k: f32) -> f32 {
    let h = max(k - abs(a - b), 0.) / k;
    // Only where both hold water: dry glass stays dry.
    return max(a, b) + h * h * k * .25 * smoothstep(0., k * .5, min(a, b));
}
// Drops that cling to the glass. Each layer has its own turned grid, so no rows show.
fn resting(p: vec2f, cell: f32, seed: f32, amount: f32) -> f32 {
    let c = cos(seed);
    let s = sin(seed);
    let g = vec2f(p.x * c - p.y * s, p.x * s + p.y * c) / cell + seed * 7.;
    let id = floor(g);
    let r = hash3(id + seed);
    let k = hash3(id * 1.3 + seed + 17.);
    if k.z > amount { return 0.; }
    let life = fract(fx.time * .022 * (.5 + r.x) + k.x);
    let grown = smoothstep(0., .30, life) * smoothstep(1., .96, life);
    let size = cell * (.10 + .20 * k.y * k.y) * sqrt(grown);
    let o = (fract(g) - .42 - .16 * r.yz) * cell;
    if dot(o, o) > size * size * 2.2 { return 0.; }
    // Some parts of the glass are wetter than others.
    let thick = smoothstep(-.55, .45, noise(p * 2.6 + seed * 3.));
    if k.z > amount * (.25 + .75 * thick) { return 0.; }
    var d = vec2f(o.x * c + o.y * s, -o.x * s + o.y * c);
    // Surface tension is not perfect: the outline wobbles and the bottom hangs.
    let bump = p * .55 / size;
    d += vec2f(noise(bump + seed), noise(bump + seed + 9.)) * size * .16;
    d.x *= 1. + .07 * clamp(d.y / size, -1., 1.);
    d.y *= .94;
    return cap(d, size);
}
// Drops running down, each with a trail that thins out and breaks into beads.
// x height, y what it wipes.
fn running(p: vec2f, width: f32, seed: f32, amount: f32) -> vec2f {
    let column = floor(p.x / width);
    let id = column + seed;
    let h = hash3(vec2f(id, seed));
    let k = hash3(vec2f(seed * 3., id));
    if h.z > amount { return vec2f(0.); }
    let long = mix(.30, 1.25, k.x * k.x);
    let f = fract(fx.time * (.030 + .035 * h.x) + h.y);
    // It sticks, gathers water and slides on.
    let y = 1.10 - (1.25 + long) * (f + .046 * sin(f * TAU * 3. + k.y * 6.) - .046 * sin(k.y * 6.));
    if p.y < y - .05 || p.y > y + long { return vec2f(0.); }
    let bend = (noise(vec2f(p.y * 2.3, id * 3.7)) * .24 + noise(vec2f(p.y * 7.5, id * 5.1)) * .07) * width;
    let x = p.x - (column + .5) * width - bend;
    let r = min(width * (.085 + .06 * k.z), .021);
    if abs(x) > r * 2. { return vec2f(0.); }
    let up = p.y - y;
    // Pear shaped: round below, drawn out above.
    let taper = 1. + max(up, 0.) / r * .42;
    var height = cap(vec2f(x * taper, up * select(1., .42, up > 0.)), r);
    if up > 0. {
        let fade = clamp(1. - up / long, 0., 1.);
        let lumps = noise(vec2f(p.y * 13., id * 2.3)) * .55 + noise(vec2f(p.y * 41., id * 7.9)) * .40;
        let w = r * (.16 + .50 * fade + lumps * mix(.75, .22, fade)) * smoothstep(0., .12, fade);
        if w > 0. {
            let l = x / w;
            height = join(height, w * .62 * pow(max(1. - l * l, 0.), .62), r * .25);
        }
    }
    let wiped = smoothstep(r * 1.25, r * .8, length(vec2f(x, max(abs(up) - r * .6, 0.))));
    return vec2f(height, wiped);
}
fn effect_state(uv: vec2f) -> vec4f {
    if media(uv) <= 0. && fx.attached > 0. { return vec4f(0.); }
    let old = prev(uv);
    let block = floor(uv * vec2f(textureDimensions(fx_prev)) / 8.);
    let white = (u32(block.x) + u32(block.y)) % 2u == 0u;
    if old.a != 0. && (old.a > 0.) != white { return vec4f(old.rgb, -old.a); }
    let p = place(uv);
    let q = p / fx.scale;
    let n = fx.drops;
    var run = running(q, .13, 31., n * .40);
    let b = running(q + .06, .21, 47., n * .42);
    run = vec2f(max(run.x, b.x), max(run.y, b.y));
    let wiped = max(old.g * exp(-min(fx.dt, .1) * .40), run.y);
    // A passing drop takes the small ones along; new ones settle later.
    let dry = 1. - smoothstep(.12, .55, wiped);
    var small = old.b;
    var large = abs(old.a);
    if large == 0. || hash1(block + fract(frame.time * 7.31) * 61.) < .5 {
        small = resting(q, .0150, 2.3, n * .50);
        small = max(small, resting(q, .0330, 3.7, n * .34));
        // Never 0, which means it was not worked out yet.
        large = max(resting(q, .0800, 5.2, n * .36), .000005);
    }
    var water = max(small * dry, large);
    water = join(water, run.x, .0030);
    if water <= .00001 { water = 0.; }
    return vec4f(water * fx.scale, wiped, small, select(large, -large, old.a > 0.));
}
// The layer itself, as it is seen through a drop.
fn layer(uv: vec2f) -> vec3f {
    let own = textureSampleLevel(fx_mask, fx_clamp, uv, 0.);
    return own.rgb / max(own.a, .01);
}
fn height(uv: vec2f) -> f32 { return prev(uv).r; }
// Drawn over the layer: where the glass is dry that shows as it is.
fn effect(uv: vec2f) -> vec4f {
    let m = media(uv);
    if m <= 0. { return vec4f(0.); }
    let state = prev(uv);
    // The water is worked out at half the size of the screen.
    let e = 2. / frame.size.y;
    let ey = vec2f(0., e);
    let cover = smoothstep(.15, 1.1, state.r / e);
    // Breath and fine mist on the glass, cleared where a drop ran. Drops shade the surface
    // right below them.
    let mist = fx.fog * (1. - .85 * smoothstep(.05, .6, state.g));
    let clear = (1. - .10 * mist) * (1. - .38 * smoothstep(0., 3., height(uv - ey * 3.) / e));
    let dry = vec4f(vec3f(.0050, .0062, .0080) * mist, 1. - clear);
    if cover <= 0. { return dry * m; }
    let ex = vec2f(e, 0.) * squash();
    let slope = vec2f(height(uv + ex) - height(uv - ex), height(uv + ey) - height(uv - ey)) / (2. * e);
    let n = normalize(vec3f(-slope, 1.));
    let steep = length(n.xy);
    // A drop is a tiny wide-angle lens: the whole view, upside down.
    let look = clamp(uv - n.xy * .22 * squash(), vec2f(.002), vec2f(.998));
    // Towards the rim light is bent away from the eye.
    var lens = layer(look) * 1.15 * mix(1., .10, smoothstep(.62, .97, steep));
    // Sky light gathers along the lower rim, a fainter arc along the upper.
    let rim = smoothstep(.50, .80, steep) * smoothstep(1., .86, steep);
    let low = max(n.y / max(steep, .001), 0.);
    lens += fx.tint.rgb * .16 * rim * (.12 + 1.5 * low * low) * fx.shine;
    // One small, sharp glint, only on drops large enough to hold it.
    let glint = smoothstep(.985, .998, dot(n, normalize(vec3f(-.30, -.38, .97))));
    lens += vec3f(.95, .97, 1.) * glint * smoothstep(2., 6., state.r / e) * fx.shine;
    return mix(dry, vec4f(lens * fx.intensity, 1.), cover) * m;
}
