// Burning charcoal: timber charred black and split into blocks along the grain, with
// embers breathing in the cracks and white ash on top. Made to go under the fire effect.
fn effect_state(uv: vec2f) -> vec4f { return edge_state(uv, fx.bevel); }
// Distance to the nearest crack between blocks, a number for the block, and the way
// towards that crack.
fn blocks(p: vec2f) -> vec4f {
    let cell = floor(p);
    let f = p - cell;
    var near = vec2f(0.);
    var offset = vec2f(0.);
    var best = 9.;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let g = vec2f(f32(x), f32(y));
            let d = g + .12 + .76 * hash3(cell + g).xy - f;
            if dot(d, d) < best { best = dot(d, d); near = d; offset = g; }
        }
    }
    var edge = 9.;
    var way = vec2f(0.);
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let g = offset + vec2f(f32(x), f32(y));
            let d = g + .12 + .76 * hash3(cell + g).xy - f;
            if dot(d - near, d - near) > .0001 {
                let to = normalize(d - near);
                let far = dot(.5 * (near + d), to);
                if far < edge { edge = far; way = to; }
            }
        }
    }
    return vec4f(edge, hash1(cell + offset + 3.7), way);
}
struct Char { deep: f32, small: f32, block: f32, height: f32, slope: vec2f }
fn ramp(x: f32, wide: f32) -> vec2f {
    // A smooth step and its slope.
    let t = clamp(x / wide, 0., 1.);
    return vec2f(t * t * (3. - 2. * t), 6. * t * (1. - t) / wide);
}
fn charred(at: vec2f) -> Char {
    // Cracks wander and fray instead of running straight.
    let q = at + curl(at * 14.) * .010 + curl(at * 47.) * .0035;
    let large = blocks(q * vec2f(8.5, 15.));
    let fine = blocks(q * vec2f(23., 46.) + 5.);
    // Blocks bulge between the cracks.
    let a = ramp(large.x, .22);
    let b = ramp(fine.x, .25);
    let slope = -.75 * a.y * large.zw * vec2f(8.5, 15.) - .20 * b.y * fine.zw * vec2f(23., 46.);
    return Char(large.x, fine.x, large.y, a.x * .75 + b.x * .20, slope);
}
fn effect(uv: vec2f) -> vec4f {
    let s = surface(uv, fx.bevel, fx.direction);
    if s.mask <= .002 { return vec4f(0., 0., 0., s.shadow); }
    let at = s.skin / fx.scale;
    let c = charred(at);
    let height = c.height;
    let across = normalize(cross(s.normal, s.tangent));
    let e = .0016;
    let grain = textureSampleLevel(fx_wood, fx_repeat, at * 1.9, 1, .5).g;
    let grain_x = textureSampleLevel(fx_wood, fx_repeat, (at + vec2f(0., e)) * 1.9, 1, .5).g;
    let dx = c.slope.x * e;
    let dy = c.slope.y * e + (grain_x - grain) * .35;
    let n = normalize(s.normal - (s.tangent * dx + across * dy) * 2.2);
    let eye = viewer(uv);

    // Char is nearly black with a silky, graphite sheen.
    let key = normalize(vec3f(-.45, -.70, .62));
    let char_color = vec3f(.016, .015, .016) * (.5 + 1.5 * grain + .5 * c.block);
    var color = char_color * (studio(n, 1.) * 2. + 1.6 * max(dot(n, key), 0.));
    let r = reflect(-eye, n);
    let facing = clamp(dot(n, eye), 0., 1.);
    color += min(studio(r, .42), vec3f(5.)) * (.030 + .20 * pow(1. - facing, 5.)) * height;

    // Ash settles on faces that look up and crumbles off the rest.
    let powder = .5 + .5 * fbm(at * 21.) + .35 * noise(at * 130.);
    let up = .35 + .65 * smoothstep(-.2, .7, -n.y);
    let ash = clamp(smoothstep(.50, 1.05, powder * up + .25 * fx.ash) * fx.ash, 0., 1.) * height;
    color = mix(color, vec3f(.34, .33, .32) * (.25 + .9 * max(dot(n, key), 0.)) * (.7 + .5 * powder), ash * .75);

    // Embers: air moves through the cracks and the glow breathes with it.
    let t = fx.time;
    let draft = .5 + .5 * noise(at * 3.4 + vec2f(t * .11, -t * .23)) + .30 * noise(at * 9. - vec2f(0., t * .5));
    let fed = clamp(draft * .8 + .35 * (c.block - .5) + .40 * fx.level + .10, 0., 1.5) * fx.heat;
    let wide = .035 + .10 * fed * fx.cracks;
    let crack = exp(-pow(c.deep / wide, 1.5)) + .40 * exp(-c.small / (.35 * wide + .01)) * smoothstep(.45, 1., fed);
    let skin_glow = smoothstep(.75, 1.35, fed) * (.35 + .4 * grain) * (1. - ash);
    let heat = clamp(crack * (.35 + .60 * fed) + skin_glow * .42, 0., 1.2);
    let flicker = 1. + .10 * noise(vec2f(t * 5., c.block * 31.));
    let ember = glow(fx.tint.rgb, heat * .80) * (pow(heat, 2.2) * 4.2) * flicker;
    // Deep cracks without fire stay black.
    color *= mix(.12, 1., smoothstep(0., .10, c.deep));
    color += ember;
    color = mix(color, color * s.own * 1.5, fx.own_color);
    return vec4f(color * fx.intensity * s.mask, s.mask + s.shadow);
}
