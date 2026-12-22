// Rain in the air: far drops are a fine veil, near ones long blurred streaks. It
// splashes where it lands on the layers.
// Out of focus lamps in the distance.
fn lights(p: vec2f) -> vec3f {
    var sum = vec3f(0.);
    if fx.lights <= 0. || p.y > .72 { return sum; }
    let soft = .18 + .50 * min(fx.fog, 1.4);
    for (var l = 0; l < 3; l++) {
        let cell = .15 + .04 * f32(l);
        let move_x = f32(l) * 1.7 + fx.time * .004 * f32(l + 1);
        let g = (p + vec2f(move_x, 0.)) / cell;
        // No lamp reaches further than the four nearest cells.
        for (var i = 0; i < 2; i++) {
            for (var j = 0; j < 2; j++) {
                let id = floor(g - .5) + vec2f(f32(i), f32(j));
                let r = hash3(id + f32(l) * 19.);
                let k = hash3(id * 1.9 + f32(l) * 7. + 4.);
                let at = (id + .2 + .6 * r.xy) * cell;
                // Mostly low, higher at the sides.
                let x = abs(at.x - move_x) / (.5 * frame.size.x / frame.size.y);
                let here = step(k.x, .85 * smoothstep(.26 + .34 * x * x, .06, at.y) * min(fx.lights, 1.6)) * step(0., at.y + .05);
                if here <= 0. { continue; }
                let size = .022 + .030 * r.z;
                let d = length((g - id - .2 - .6 * r.xy) * cell) / size;
                let disc = smoothstep(1. + soft * .5, 1. - soft, d) * (.75 + .25 * smoothstep(.3, .9, d));
                var color = vec3f(1., .40, .06);
                if k.y > .66 { color = vec3f(.10, .50, .52); }
                if k.y > .82 { color = vec3f(1., .62, .30); }
                if k.y > .92 { color = vec3f(1., .04, .03); }
                sum += color * disc * here * (.06 + .85 * k.z * k.z * k.z);
            }
        }
    }
    return sum * fx.lights * (.75 + .6 * fx.level);
}
const DROPS: f32 = 500.;
// One drop on its way down, again and again, each time somewhere else.
fn sprite(i: u32) -> Sprite {
    let own_id = vec2f(f32(i % 251u), f32(i / 251u));
    let h = hash3(own_id + .5);
    // From far, thin and slow to close: mostly far ones.
    let z = h.x * h.x;
    // Drawn out by the exposure.
    let long = mix(.030, .12, z);
    let high = 1. + 2. * long;
    let turns = fx.time * mix(1.1, 3.1, z) * (.88 + .24 * h.z) / high + h.y;
    let r = hash3(own_id * 1.7 + floor(turns) * 3.1 + 7.);
    let fallen = fract(turns) * high;
    // Straight down unless there is wind.
    let lean = fx.wind * .45;
    let across = frame.size.x / frame.size.y + .02 + abs(lean);
    let at = vec2f((r.y - .5) * across + lean * (fallen - .5), 1. + long - fallen);
    let wide = mix(.0007, .0022, z);
    // One thinner than a pixel would come and go: wider and dimmer instead.
    let drawn = max(wide, .5 / frame.size.y);
    let here = clamp((DROPS * fx.drops - f32(i)) / 50., 0., 1.);
    let light = mix(.30, .16, z) * (.45 + r.z) * wide / drawn * here;
    return Sprite(at, vec2f(-lean, 1.) * long, drawn * 2.4, vec4f(light, 0., 0., 0.), vec4f(0.));
}
fn sprite_light(c: vec2f, uv: vec2f, a: vec4f, b: vec4f) -> vec4f {
    // Thinner at both ends.
    let water = a.x * exp(-c.x * c.x * 5.76) * (1. - c.y * c.y);
    var lamps = vec3f(0.);
    if fx.lights > 0. { lamps = prev(uv).rgb * (1. - media(uv)); }
    return caught(water, lamps);
}
// Drops catch whatever light there is around them: less than nothing hides the picture,
// so it shines through brighter.
fn caught(water: f32, lamps: vec3f) -> vec4f {
    let w = water * fx.intensity;
    return vec4f((fx.tint.rgb * (.75 + .5 * fx.level) + lamps * .6) * w, -.8 * w);
}
// Where something to land on is near.
fn effect_still(uv: vec2f) -> vec4f {
    if fx.splash <= 0. { return vec4f(0.); }
    let top = .034 * max(fx.splash_height, .15);
    var near = 0.;
    for (var i = 0; i < 15; i++) {
        near += media(uv + vec2f((f32(i % 3) - 1.) * .012 * max(fx.splash_spread, 1.) * squash().x, top * (f32(i / 3) + 1.) / 5.));
    }
    return vec4f(near);
}
// The lamps are out of focus, so they are drawn small.
fn effect_state(uv: vec2f) -> vec4f { return vec4f(lights(place(uv)), 0.); }
// Drops bursting on the upper edges of layers.
fn splashes(uv: vec2f, p: vec2f) -> f32 {
    let top = .034 * max(fx.splash_height, .15);
    if still(uv).r <= 0. { return 0.; }
    var sum = 0.;
    // Small enough steps not to jump over the strokes of letters.
    let steps = i32(clamp(ceil(top / .0045), 8., 30.));
    let cell = .017 * max(1., .75 * fx.splash_spread);
    for (var i = -1; i <= 1; i++) {
        let column = floor(p.x / cell) + f32(i);
        let pace = hash3(vec2f(column, 3.));
        let clock = fx.time * (1.7 + 1.3 * pace.x) + pace.y * 9.;
        let k = hash3(vec2f(column, floor(clock)));
        if k.x > .75 * fx.splash { continue; }
        let x = (column + .2 + .6 * k.y) * cell;
        // Where this drop landed.
        var hit = -1.;
        var free = 0.;
        for (var j = 0; j <= steps; j++) {
            let at = top * f32(j) / f32(steps);
            if media(unplace(vec2f(x, p.y - at))) > .5 { hit = at; break; }
            free = at;
        }
        if hit <= 0. { continue; }
        for (var j = 0; j < 4; j++) {
            let mid = (free + hit) * .5;
            if media(unplace(vec2f(x, p.y - mid))) > .5 { hit = mid; } else { free = mid; }
        }
        let f = fract(clock);
        for (var j = 0; j < i32(fx.splash_drops + .5); j++) {
            let v = hash3(vec2f(column + f32(j) * 17., floor(clock) + 5.));
            let way = vec2f((v.x - .5) * .030 * fx.splash_spread, (.014 + .022 * v.y) * fx.splash_height);
            let d = vec2f(p.x - x, hit) - vec2f(way.x * f, way.y * f * 2.2 - .052 * fx.splash_height * f * f);
            let size = (.0007 + .0007 * v.z) * fx.splash_size;
            sum += exp(-dot(d, d) / (size * size)) * (1. - f);
        }
        // The flat ring it leaves.
        let ring = vec2f((p.x - x) / ((.002 + .007 * f) * fx.splash_spread + .0005), hit / (.0012 * fx.splash_size));
        sum += exp(-dot(ring, ring)) * (1. - f) * .35;
    }
    return sum;
}
fn effect(uv: vec2f) -> vec4f {
    let p = place(uv);
    var open = 1.;
    if fx.splash > 0. { open = 1. - media(uv); }
    var lamps = vec3f(0.);
    if fx.lights > 0. { lamps = prev(uv).rgb * open; }
    // Fine spray hangs in the air, thicker towards the ground.
    let veil = fx.fog * (.40 + .60 * (1. - p.y) * (1. - p.y)) * (.75 + .35 * noise(vec2f(p.x * 1.3 + fx.time * fx.wind * .1, p.y * 1.7 + fx.time * .12)));
    let color = lamps + fx.tint.rgb * veil * .045 * mix(.35, 1., open);
    var sum = vec4f(color * fx.intensity, clamp(veil * .10, 0., 1.) * open);
    if open > 0. && fx.splash > 0. {
        let drops = splashes(uv, p) * 1.1 * fx.splash_light * open;
        if drops > 0. { sum += vec4f(caught(drops, lamps).rgb, 0.); }
    }
    return sum;
}
