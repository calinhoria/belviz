// Smoke: layers of soft clouds that shade themselves, lit from both sides.
fn billow(p: vec2f, octaves: i32) -> f32 {
    // Soft noise for the mass, rounded bulges on top of it.
    var q = p;
    var sum = 0.;
    var amp = .5;
    for (var i = 0; i < octaves; i++) {
        let n = noise(q);
        sum += amp * mix(.5 + .7 * n, min(abs(n) * 1.9, 1.), .42);
        q = mat2x2f(1.62, 1.18, -1.18, 1.62) * q + vec2f(3.1, 7.7);
        amp *= .5;
    }
    return sum;
}
// How thick the smoke is at one depth; z runs from 0 far to 1 close.
fn cloud(p: vec2f, z: f32, octaves: i32) -> f32 {
    let t = fx.time;
    var q = p * mix(1.9, 1.25, z) / fx.scale + vec2f(z * 7.3 - fx.wind * t * .10, z * 3.1 - t * .045 * (.7 + .6 * z));
    q += curl(q * .6 + vec2f(z * 5., t * .02)) * .05 * fx.turbulence;
    let body = billow(q, octaves);
    // Tall at the sides, low in the middle, as a stage for what is in front.
    let x = clamp(abs(p.x) / (.5 * frame.size.x / frame.size.y), 0., 1.2);
    let top = fx.height * (mix(.30, .12, z) + .72 * pow(x, 1.8) * fx.sides + .10 * fx.level);
    return smoothstep(.44, .86, body + clamp((top - p.y) / .50, -1., .13));
}
fn volume(p: vec2f) -> vec4f {
    let half_width = .5 * frame.size.x / frame.size.y;
    var sum = vec4f(0.);
    // From the closest layer to the farthest, until nothing shows through.
    for (var i = 7; i >= 0; i--) {
        let z = f32(i) / 7.;
        let d = cloud(p, z, 6);
        if d <= .004 { continue; }
        var light = vec3f(.016, .019, .026);
        for (var k = 0; k < 2; k++) {
            let to = select(vec2f(-half_width - .05, 1.0), vec2f(half_width + .05, .80), k == 1) - p;
            let dir = normalize(to);
            // Smoke standing between here and the light darkens this place.
            let thick = cloud(p + dir * .045, z, 4) + cloud(p + dir * .12, z, 3) * 1.4;
            let through = exp(-thick * 2.6) + .07 * exp(-thick * .6);
            let warm = mix(vec3f(1.), vec3f(1.75, .70, .22), select(0., fx.warmth, k == 1));
            light += warm * through * .95 / (.30 + dot(to, to) * 2.4);
        }
        let a = (1. - exp(-d * 1.2)) * (1. - sum.a);
        sum += vec4f(fx.tint.rgb * light * a, a);
        if sum.a > .985 { break; }
    }
    return sum;
}
// Soft all over, so it is worked out at a third of the screen and enlarged.
fn effect_state(uv: vec2f) -> vec4f { return volume(place(uv)); }
fn effect(uv: vec2f) -> vec4f {
    // Dithered: such slow gradients would show bands.
    let c = prev(uv) * (1. + .03 * (hash1(floor(uv * frame.size)) - .5));
    // Most of it drifts behind the layers.
    let part = 1. - media(uv) * (1. - fx.veil);
    return vec4f(c.rgb * fx.intensity * 1.5, c.a) * part;
}
