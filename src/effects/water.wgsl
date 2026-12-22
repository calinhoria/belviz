// Water. On the scene: below the surface, with the sun breaking through the waves.
// On components: they become vessels filled with moving water.
fn swell(p: vec2f, t: f32) -> f32 {
    // Waves of several lengths and directions; long ones travel faster.
    var h = 0.;
    var q = p;
    var amp = .5;
    var k = 1.;
    for (var i = 0; i < 5; i++) {
        let a = f32(i) * 1.9 + .4;
        let dir = vec2f(cos(a), sin(a));
        let warp = noise(q * .9 * k + f32(i) * 3.) * 1.1;
        h += amp * sin(dot(q, dir) * 3.1 * k + t * sqrt(k) * 1.25 + warp * 2.);
        amp *= .52;
        k *= 1.85;
    }
    return h;
}
// The light under water. It is soft, so it is worked out at half size.
fn glowing(uv: vec2f) -> vec3f {
    let p = place(uv);
    let t = fx.time * .8;
    let sun = vec2f(-.30 * frame.size.x / frame.size.y, 1.06);
    let deep = fx.tint.rgb;
    let toward = length((p - sun) * vec2f(.75, 1.));
    var color = deep * (.030 + .60 * exp(-toward * 1.75) + .16 * exp(-(1. - p.y) * 2.6));

    // The surface seen from below, squeezed together towards the horizon.
    let horizon = .60;
    let rise = p.y - horizon + .022 * fx.waves * noise(vec2f(p.x * 2.4 - t * .2, t * .25));
    if rise > 0. {
        let far = .105 / (rise + .030);
        let q = vec2f(p.x * far * 2.4, far * 4.6) / fx.scale;
        let e = .06;
        let h = swell(q, t);
        let slope = vec2f(swell(q + vec2f(e, 0.), t), swell(q + vec2f(0., e), t)) - h;
        let face = slope / e * .30 * fx.waves * smoothstep(0., .22, rise);
        // Steep waves let the sky in, flat ones mirror the deep (Snell's window).
        let open = smoothstep(.10, 1.15, face.y * .9 + .50 + rise * .95 - .20 * abs(face.x));
        let glare = exp(-length((p - sun) * vec2f(.55, 1.4)) * 2.6);
        let sky = mix(deep * 1.9 + vec3f(.02, .10, .13), vec3f(.95, 1., .92), glare);
        let near = smoothstep(0., .20, rise);
        let mirror = deep * (.10 + .16 * h);
        color = mix(color, mirror + sky * open * open * (.22 + 1.3 * glare), near * .85);
        let net = caustics(q * .62, t * 1.4);
        color += (deep * 1.8 + vec3f(.04, .16, .18)) * net * smoothstep(.02, .20, rise) * (.22 + 1.3 * glare) * fx.caustics;
        color += vec3f(1., .98, .85) * pow(open, 6.) * glare * 2.5;
    }
    // Thin bright threads hanging under the surface.
    let under = p * vec2f(2.4, 6.5) / fx.scale;
    let band = exp(-pow((p.y - .63) / .15, 2.));
    color += deep * 1.7 * caustics(under, t) * band * .55 * fx.caustics;

    // Rays fan out from the sun and flicker as waves pass in front of it.
    let d = p - sun;
    let angle = atan2(d.x, -d.y);
    let beams = .55 * noise(vec2f(angle * 9., t * .22)) + .40 * noise(vec2f(angle * 23., -t * .35 + 4.)) + .22 * noise(vec2f(angle * 51., t * .5));
    let fade = exp(-length(d) * 1.75) * smoothstep(1.35, .2, abs(angle));
    color += (deep * 1.5 + vec3f(.10, .22, .20)) * pow(max(beams + .42, 0.), 2.) * fade * 1.9 * fx.rays * (1. + .6 * fx.level);

    return color;
}
fn effect_state(uv: vec2f) -> vec4f {
    if fx.attached <= 0. { return vec4f(glowing(uv), 1.); }
    return edge_state(uv, fx.bevel);
}
fn scene(uv: vec2f) -> vec4f {
    let p = place(uv);
    let t = fx.time * .8;
    let deep = fx.tint.rgb;
    // What is behind sways and loses its red with distance.
    let sway = curl(p * 2.2 + vec2f(t * .15, -t * .1)) * .011 * fx.waves;
    let back = below(uv + sway * squash()) * mix(vec3f(1.), deep * 1.6, .65);
    var color = prev(uv).rgb;
    let d = p - vec2f(-.30 * frame.size.x / frame.size.y, 1.06);
    let fade = exp(-length(d) * 1.75) * smoothstep(1.35, .2, abs(atan2(d.x, -d.y)));
    // Specks and small bubbles drifting up.
    for (var l = 0; l < 3; l++) {
        let cell = .05 + .05 * f32(l);
        let g = (p + vec2f(noise(vec2f(p.y * 3., f32(l))) * .03, -t * (.012 + .02 * f32(l)))) / cell;
        let r = hash3(floor(g) + f32(l) * 9.);
        let s = length(fract(g) - .2 - .6 * r.xy) * cell;
        let w = .0012 + .0016 * r.z * f32(l);
        color += (deep + .25) * exp(-s * s / (w * w)) * step(r.z, .30 * fx.bubbles) * (.18 + fade * 1.2);
    }
    let a = clamp(fx.depth, 0., 1.);
    // `back` replaces the picture below, so that it can sway.
    return vec4f((back * (1. - a * .86) + color * mix(.5, 1., a)) * fx.intensity, 1.);
}
fn effect(uv: vec2f) -> vec4f {
    if fx.attached <= 0. { return scene(uv); }
    let s = surface(uv, fx.bevel, 0.);
    if s.mask <= .002 { return vec4f(0., 0., 0., s.shadow); }
    let p = place(uv);
    let t = fx.time;
    // The level is measured between the lower and the upper end of the component.
    let low = 1. - (fx.bounds.w - .05);
    let high = 1. - (fx.bounds.y + .03);
    let slosh = .016 * sin(p.x * 5.5 + t * 1.9) + .010 * sin(p.x * 12.7 - t * 2.7)
        + .006 * sin(p.x * 29. + t * 4.1) + .010 * noise(vec2f(p.x * 6., t * .9));
    let power = fx.waves * min((high - low) * 5., 1.) * (.55 + 1.1 * fx.level);
    let line = mix(low, high, clamp(fx.fill, 0., 1.)) + slosh * power;
    let depth = line - p.y;
    let wet = select(smoothstep(-.0012, .0012, depth), 1., fx.fill >= 1.);

    let q = s.skin * 9. / fx.scale;
    let e = .05;
    let h = swell(q, t * 1.3);
    let slope = (vec2f(swell(q + vec2f(e, 0.), t * 1.3), swell(q + vec2f(0., e), t * 1.3)) - h) / e;
    let n = normalize(s.normal + vec3f(-slope * .085 * fx.waves * wet, 0.));
    let eye = viewer(uv);
    let steep = 1. - s.normal.z;
    let r = reflect(-eye, n);
    let facing = clamp(dot(n, eye), 0., 1.);
    let fresnel = .02 + .98 * pow(1. - facing, 5.);

    // Bent through a body of water, darker and more colored where it is thick.
    let bend = -n.xy * squash() * (.030 + .05 * fx.bevel) * (1. + 1.4 * steep);
    let split = .05;
    var back = vec3f(below(uv + bend * (1. - split)).r, below(uv + bend).g, below(uv + bend * (1. + split)).b);
    // The component is still there, behind or under the water.
    let bent = textureSampleLevel(fx_mask, fx_clamp, uv + bend * .6 * wet, 0.);
    let inner = bent.rgb / max(bent.a, .001);
    back = mix(back, inner, fx.own_color * smoothstep(.2, .9, bent.a));
    let tint = fx.tint.rgb;
    let thick = .55 + .8 * clamp(depth * 4., 0., 1.);
    var water = back * pow(max(tint, vec3f(.03)), vec3f(thick * .8));
    water += tint * (.20 + .16 * (1. - clamp(depth * 5., 0., 1.)) + .07 * h);
    water += (tint + .25) * caustics(q * .42 + s.normal.xy * .5, t * 1.5) * .75 * fx.caustics;
    for (var l = 0; l < 3; l++) {
        let cell = .020 + .013 * f32(l);
        let g = (p + vec2f(sin(p.y * 40. + t * 2. + f32(l)) * .0025, -t * (.035 + .03 * f32(l)))) / cell;
        let k = hash3(floor(g) + f32(l) * 5.);
        let d = (fract(g) - .3 - .4 * k.xy) * cell;
        let size = cell * (.07 + .13 * k.z);
        let l2 = length(d) / size;
        let ring = smoothstep(1., .85, l2) * (.25 + .75 * smoothstep(.45, .95, l2));
        water += (tint + .5) * ring * step(k.z, .40 * fx.bubbles) * .55;
    }
    // Bright meniscus at the surface.
    water += (tint + .55) * exp(-abs(depth - .0022) / .0018) * .9 * step(fx.fill, .999);

    // The empty part stays visible as thin glass.
    let empty = mix(below(uv + bend * .35) * .85, inner, fx.own_color) + s.own * .25 * steep;
    var color = mix(empty, water, wet);
    color += (min(studio(r, .06), vec3f(9.)) * fresnel + vec3f(.9) * pow(steep, 3.) * .16) * fx.shine * (1. + .4 * fx.level);
    return vec4f(color * fx.intensity * s.mask, s.mask + s.shadow);
}
