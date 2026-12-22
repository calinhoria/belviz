// Brushed or polished metal reflecting a photo of a studio.
// Scratches all run one way, so reflections stretch across them (anisotropy).
fn effect_state(uv: vec2f) -> vec4f { return edge_state(uv, fx.bevel); }
// The direction the metal faces, with its scratches, and the scratches themselves.
fn facing(uv: vec2f, s: Surface) -> vec4f {
    let at = s.skin / fx.scale;
    // Scratches from coarse to as fine as the screen can show.
    let finest = min(720., frame.size.y * .38) * min(fx.scale, 1.);
    let streaks = .45 * noise(vec2f(at.x * 1.1, at.y * 70.))
        + .40 * noise(vec2f(at.x * 2.3 + 7., at.y * 230.))
        + .45 * noise(vec2f(at.x * 5. + 3., at.y * finest));
    let across = normalize(cross(s.normal, s.tangent));
    // No real sheet is perfectly flat.
    let warp = curl(at * 1.7 + 5.) * .022 + curl(at * 5.) * .006;
    return vec4f(normalize(s.normal + across * streaks * .05 * fx.brushed + vec3f(warp, 0.)), streaks);
}
// That does not change on flat components that stay where they are.
fn effect_still(uv: vec2f) -> vec4f {
    if media(uv) <= .002 { return vec4f(0.); }
    return facing(uv, surface(uv, fx.bevel, fx.direction));
}
fn effect(uv: vec2f) -> vec4f {
    var s: Surface;
    var turned: vec4f;
    if textureDimensions(fx_form).x > 1u {
        s = surface(uv, fx.bevel, fx.direction);
        if s.mask > .002 { turned = facing(uv, s); }
    } else {
        s = flat_surface(uv, fx.bevel, fx.direction);
        turned = still(uv);
        s.normal = turned.xyz;
        s.tangent = s.tangent - s.normal * dot(s.normal, s.tangent);
    }
    if s.mask <= .002 { return vec4f(0., 0., 0., s.shadow); }
    let n = normalize(turned.xyz + vec3f(0., 0., .0001));
    let streaks = turned.w;
    let across = normalize(cross(n, s.tangent));
    let eye = viewer(uv);
    let spread = min(.34 * fx.brushed, .8);
    var light = vec3f(0.);
    var total = 0.;
    for (var i = -1; i <= 1; i++) {
        let x = f32(i) * .8;
        let w = exp(-2.2 * x * x);
        let r = reflect(-eye, normalize(n + across * x * spread));
        light += min(studio(r, fx.roughness), vec3f(5.)) * w;
        total += w;
    }
    light /= total;
    light *= 1. + .22 * streaks * fx.brushed;
    let base = mix(fx.tint.rgb, s.own, fx.own_color);
    let toward = clamp(dot(n, eye), 0., 1.);
    let fresnel = base + (max(vec3f(1. - fx.roughness), base) - base) * pow(1. - toward, 5.);
    let color = fresnel * light * fx.shine * (1. + .35 * fx.level);
    return vec4f(color * fx.intensity * s.mask, s.mask + s.shadow);
}
