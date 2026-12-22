// Fire that feeds on its own last picture: every frame lifts the flames, bends and cools
// them. That costs a few looks per pixel and moves like a fluid.

// Local flame height: low in the middle, tall at the sides.
fn reach(x: f32) -> f32 {
    let s = clamp(abs(x) / (.5 * frame.size.x / frame.size.y), 0., 1.3);
    let sides = smoothstep(.38, 1., s);
    return fx.height * (.30 + .95 * sides * fx.sides) * (.78 + .5 * fx.level + .18 * fx.beat);
}
const RISE: f32 = .62;

// How much heat reaches this place: the flames of the last frame, a little higher, bent by
// the air and cooler. Tongues and curls come from that alone. `life` is how long they burn.
fn risen(p: vec2f, life: f32) -> vec3f {
    let t = fx.time;
    let a = p / fx.scale;
    var v = curl(a * vec2f(4.5, 3.) + vec2f(0., -t * 1.3)) * .13;
    v += curl(a * vec2f(13., 7.) + vec2f(5., -t * 3.6)) * .085;
    v = v * fx.turbulence + vec2f(fx.wind * .35, RISE);
    let dt = min(fx.dt, .05);
    let old = prev(unplace(p - v * dt)).r;
    // Some of it cools faster: that part travels along.
    let uneven = noise(vec2f(a.x * 17., (a.y - t * RISE * .85) * 6.));
    return vec3f(old - dt / max(life, .05) * (1. + 1.5 * uneven), v * dt);
}
// Colour of the heat. Fine folds keep it from looking soft, though it was drawn small.
fn burning(heat: f32, p: vec2f) -> vec3f {
    if heat <= .01 { return vec3f(0.); }
    let a = p / fx.scale;
    let fold = noise(vec2f(a.x * 30., (a.y - fx.time * RISE) * 8.) + heat * 2.);
    let h = heat - .10 + .20 * exp(-fold * fold * 18.);
    let hot = clamp(h * 1.05, 0., 1.);
    return glow(fx.tint.rgb, hot) * (.25 + 2.6 * hot * hot * hot) * smoothstep(0., .22, h);
}
// A small map of where flames on components can be: anything above something to burn.
const STILL: f32 = 8.;
fn effect_still(uv: vec2f) -> vec4f {
    if fx.attached <= 0. { return vec4f(0.); }
    let cell = STILL / frame.size.y;
    let high = .20 * fx.height * 1.75 * 1.2 + .02;
    let rows = min(i32(ceil(high / cell)), 64);
    for (var y = -1; y <= rows; y++) {
        // Flames lean further the higher they are.
        let up = f32(y) * cell;
        let wide = (.02 + .30 * max(up, 0.)) * squash().x;
        for (var x = -3; x <= 3; x++) {
            if media(uv + vec2f(f32(x) / 3. * wide, up)) > 0. { return vec4f(1.); }
        }
    }
    return vec4f(0.);
}
// The heat, at half size.
fn effect_state(uv: vec2f) -> vec4f {
    let p = place(uv);
    if fx.attached > 0. {
        if still(uv).r <= 0. { return vec4f(0.); }
        let life = .20 * fx.height * (.75 + .6 * fx.level + .2 * fx.beat) / RISE * 1.5;
        let up = risen(p, life);
        // Also what it passed since the last frame, or a slow screen would show steps.
        let on = max(media(uv), max(media(unplace(p - up.yz * .33)), media(unplace(p - up.yz * .67))));
        let fuel = on * (.72 + .45 * noise(p * vec2f(16., 9.) + vec2f(0., -fx.time * 1.7)));
        return vec4f(clamp(max(up.x, fuel), 0., 1.2));
    }
    let high = reach(p.x);
    if p.y > high * 2. + .05 { return vec4f(0.); }
    let fuel = smoothstep(.035, .0, p.y) * (.80 + .55 * noise(vec2f(p.x * 5., fx.time * 1.1)) + .35 * noise(vec2f(p.x * 14., fx.time * 2.3)));
    return vec4f(clamp(max(risen(p, high / RISE * 1.25).x, fuel), 0., 1.2));
}

// Sparks fly up from the flames and go out.
fn sprite(i: u32) -> Sprite {
    let own = vec2f(f32(i), 3.7);
    let h = hash3(own);
    let turns = fx.time * (.35 + .45 * h.x) + h.y;
    let r = hash3(own + floor(turns) * 7.3);
    let f = fract(turns);
    let aspect = frame.size.x / frame.size.y;
    var at = vec2f((r.x - .5) * aspect, 0.);
    if fx.attached > 0. {
        // From anywhere on the layers.
        let on = mix(fx.bounds.xy, fx.bounds.zw, vec2f(.1 + .8 * r.x, .55 + .4 * r.y));
        at = place(on) + vec2f(0., f * .30 * fx.height);
    } else {
        at.y = f * (reach(at.x) * 1.5 + .25);
    }
    at.x += noise(vec2f(at.y * 2.2 - fx.time * .5, h.z * 30.)) * .07 + fx.wind * .3 * f;
    let wide = max(mix(.0010, .0022, r.z), .7 / frame.size.y);
    let light = (1. - f) * (1. - f) * (.55 + .45 * sin(fx.time * (9. + 14. * h.z))) * mix(1., 3.5, r.z * r.z);
    return Sprite(at, vec2f((r.x - .5) * .5 + fx.wind * .4, 1.) * (wide * 1.5 + .006 * r.y), wide * 1.6, vec4f(glow(fx.tint.rgb, .75) * light, 0.), vec4f(0.));
}
fn sprite_light(c: vec2f, uv: vec2f, a: vec4f, b: vec4f) -> vec4f {
    let l = max(1. - dot(c, c), 0.);
    return vec4f(min(a.rgb * l * l * (1. - media(uv)), vec3f(1.5)) * fx.intensity, 0.);
}

fn attached(uv: vec2f, p: vec2f) -> vec4f {
    // The artwork stays readable: flames start outside it, its edge smoulders.
    let m = media(uv);
    var color = vec3f(0.);
    if m > 0. {
        let e = vec2f(.008, .008) * squash();
        let near = .25 * (media(uv + e) + media(uv - e) + media(uv + vec2f(e.x, -e.y)) + media(uv + vec2f(-e.x, e.y)));
        let edge = clamp(1. - near, 0., 1.) * m;
        if edge > 0. { color = glow(fx.tint.rgb, .55) * edge * (.65 + .6 * noise(p * 22. + vec2f(0., -fx.time * .7)) + .25 * fx.level) * .45; }
    }
    if m < 1. { color += burning(prev(uv).r, p) * (1. - m); }
    return vec4f(color * fx.intensity, 0.);
}
fn effect(uv: vec2f) -> vec4f {
    let p = place(uv);
    if fx.attached > 0. { return attached(uv, p); }
    let heat = prev(uv).r;
    var color = burning(heat, p);
    let cover = smoothstep(.05, .8, heat) * .6;
    color += glow(fx.tint.rgb, .25) * exp(-p.y * 7. / max(reach(p.x), .05)) * .10;
    // Thin smoke above the flames.
    if fx.smoke > 0. && p.y > .25 {
        let drift = p * vec2f(2.2, 1.5) - vec2f(fx.wind * fx.time * .1, fx.time * .16);
        let haze = smoothstep(-.5, 1.1, .5 * noise(drift) + .5 * noise(drift * 2.3 + 7.) + .4 * noise(drift * 5.1)) * smoothstep(.25, .9, p.y) * fx.smoke;
        color += vec3f(.016, .015, .015) * haze * (1. - cover);
    }
    return vec4f(color * fx.intensity, clamp(cover * fx.intensity, 0., 1.));
}
