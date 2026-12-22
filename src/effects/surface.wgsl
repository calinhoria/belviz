// Materials: the component seen as a real body with rounded edges, and the photo
// studio it stands in. A material's effect_state() must return edge_state().
// Directions: x points right, y down and z towards the viewer.
struct Surface {
    mask: f32,
    own: vec3f,     // the component's own color
    normal: vec3f,
    tangent: vec3f, // along the grain
    skin: vec2f,    // place on the surface in screen heights: along and across the grain
    solid: bool,    // a sphere, cube or prism
    shadow: f32,    // dropped on what is behind
}
const SPOTS: i32 = 28;
// Even spiral over a disc of radius 1.
fn spot(i: i32, count: i32) -> vec2f {
    let a = f32(i) * 2.39996323;
    return vec2f(cos(a), sin(a)) * sqrt((f32(i) + .5) / f32(count));
}
fn squash() -> vec2f { return vec2f(frame.size.y / frame.size.x, 1.); }
// Widths of the soft, middle and crisp part of the edge, in screen heights.
fn widths(bevel: f32) -> vec3f { return (.004 + .034 * bevel) * vec3f(1., .4, .16); }
// The shape, softened at three widths: its slopes become the rounded surface.
fn edge_state(uv: vec2f, bevel: f32) -> vec4f {
    if fx.attached <= 0. || any(uv < fx.bounds.xy) || any(uv > fx.bounds.zw) { return vec4f(0.); }
    let w = widths(bevel);
    // Solids know their own surface; only their shadow comes from here.
    if textureDimensions(fx_form).x > 1u {
        let e = squash() * w.x;
        let body = solid(uv).x + solid(uv + e).x + solid(uv - e).x + solid(uv + vec2f(e.x, -e.y)).x + solid(uv + vec2f(-e.x, e.y)).x;
        if body > .5 {
            var soft = 0.;
            for (var i = 0; i < 8; i++) { soft += media(uv + spot(i, 8) * e) / 8.; }
            return vec4f(soft, soft, soft, 1.);
        }
    }
    // Deep inside and far outside there is no edge to soften.
    var near = media(uv);
    for (var i = 0; i < 16; i++) {
        let a = f32(i) * TAU / 8. + f32(i / 8) * .39;
        near += media(uv + vec2f(cos(a), sin(a)) * squash() * w.x * select(.5, 1., i < 8));
    }
    if near <= 0. { return vec4f(0.); }
    if near >= 16.999 { return vec4f(1.); }
    var sum = vec3f(0.);
    // A narrow edge on a small screen needs fewer looks.
    let count = clamp(i32(w.x * frame.size.y * 1.1) + 8, 12, SPOTS);
    for (var i = 0; i < count; i++) {
        let d = spot(i, count) * squash();
        sum += vec3f(media(uv + d * w.x), media(uv + d * w.y), media(uv + d * w.z));
    }
    return vec4f(sum / f32(count), 1.);
}
fn tilt(uv: vec2f, bevel: f32) -> vec2f {
    let w = widths(bevel) * .8;
    // Flat, away from the edges.
    let k = vec2f(w.x, 0.);
    let lowest = min(min(prev(uv + k.xy * squash()).r, prev(uv - k.xy * squash()).r), min(prev(uv + k.yx).r, prev(uv - k.yx).r));
    if lowest >= .9995 && prev(uv).r >= .9995 { return vec2f(0.); }
    let count = select(16, 10, frame.size.y < 800.);
    var gx = vec3f(0.);
    var gy = vec3f(0.);
    var sum = vec3f(0.);
    for (var i = 0; i < count; i++) {
        let a = f32(i) * TAU / f32(count);
        let d = vec2f(cos(a), sin(a));
        let e = d * squash();
        let s = vec3f(prev(uv + e * w.x).r, prev(uv + e * w.y).g, prev(uv + e * w.z).b);
        sum += s;
        gx -= d.x * s;
        gy -= d.y * s;
    }
    let share = vec3f(.5, .45, .45) / max(sum, vec3f(.5));
    let t = vec2f(dot(gx, share), dot(gy, share)) * 1.7;
    let l = length(t);
    // Never past vertical.
    return t / max(l, .0001) * .985 * tanh(l);
}
fn upright(t: vec2f) -> vec3f { return vec3f(t, sqrt(max(1. - dot(t, t), .0001))); }
// `angle` turns the grain of flat components, in radians.
fn surface(uv: vec2f, bevel: f32, angle: f32) -> Surface {
    var s = flat_surface(uv, bevel, angle);
    if s.mask <= .002 || fx.attached <= 0. { return s; }
    let body = solid(uv);
    if body.x > .5 {
        s.solid = true;
        s.normal = upright(body.xy - 2.);
        let size = textureDimensions(fx_skin);
        let skin = textureLoad(fx_skin, min(vec2u(uv * vec2f(size)), size - 1u), 0);
        s.skin = skin.xy;
        // The third part follows from being at a right angle to the normal.
        s.tangent = vec3f(skin.zw, -dot(s.normal.xy, skin.zw) / max(s.normal.z, .05));
        // Solids come already lit; keep only their hue.
        s.own /= max(max(max(s.own.r, s.own.g), s.own.b), .05);
    } else {
        s.normal = upright(tilt(uv, bevel));
        s.tangent = s.tangent - s.normal * dot(s.normal, s.tangent);
    }
    s.tangent = normalize(s.tangent + vec3f(.0001, 0., 0.));
    return s;
}
// The same without its edges.
fn flat_surface(uv: vec2f, bevel: f32, angle: f32) -> Surface {
    let centre = .5 * (fx.bounds.xy + fx.bounds.zw);
    let along = vec2f(cos(angle), sin(angle));
    let p = (uv - centre) / squash();
    let skin = vec2f(dot(p, along), dot(p, vec2f(-along.y, along.x)));
    var s = Surface(1., vec3f(1.), vec3f(0., 0., 1.), vec3f(along, 0.), skin, false, 0.);
    if fx.attached <= 0. { return s; }
    let m = textureSampleLevel(fx_mask, fx_clamp, uv, 0.);
    s.mask = m.a;
    let dark = prev(uv - vec2f(.3, 1.) * squash() * widths(bevel).x * .6).r;
    s.shadow = .45 * smoothstep(0., .9, dark) * (1. - m.a);
    if m.a > .002 { s.own = m.rgb / m.a; }
    return s;
}
// Towards the viewer, who stands close enough to see perspective in reflections.
fn viewer(uv: vec2f) -> vec3f { return normalize(vec3f(-(uv - .5) / squash(), 1.6)); }
// Light of a real photo studio from a direction. Average .5, lamps far brighter.
fn studio(r: vec3f, roughness: f32) -> vec3f {
    let lod = clamp(roughness, 0., 1.) * 5.;
    let edge = .5 * exp2(ceil(lod)) / 256.;
    // The main lamp is up on the left; flat faces see a soft gray wall.
    let turn = .44 + .035 * sin(fx.time * .22);
    let at = vec2f(turn - atan2(r.x, r.z) / TAU, clamp(acos(clamp(-r.y, -1., 1.)) / PI, edge, 1. - edge));
    return textureSampleLevel(fx_studio, fx_repeat, at, lod).rgb;
}
// The picture around the component, mirrored in it.
fn nearby(uv: vec2f, r: vec3f, spread: f32) -> vec3f {
    var c = vec3f(0.);
    // Turned differently in every pixel, so that copies melt into a blur.
    let a = hash1(floor(uv * frame.size)) * TAU;
    let count = select(8, 4, frame.size.y < 800.);
    let turn = mat2x2f(cos(a), sin(a), -sin(a), cos(a));
    for (var i = 0; i < count; i++) {
        c += min(below(uv + (r.xy * .26 + turn * spot(i, count) * spread) * squash()), vec3f(4.));
    }
    return c / f32(count);
}
