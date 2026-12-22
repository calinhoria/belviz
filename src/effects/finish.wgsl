// Multi-level bloom and display mapping for presets that use effects.
struct Finish { bloom: f32, encode: f32, fps: f32, hud_scale: f32 }
@group(0) @binding(0) var<uniform> frame: Finish;
@group(0) @binding(1) var linear_sampler: sampler;
@group(0) @binding(2) var scene: texture_2d<f32>;
@group(0) @binding(3) var bloom: texture_2d<f32>;
struct Vertex { @builtin(position) pos: vec4f, @location(0) uv: vec2f }
@vertex fn vs(@builtin(vertex_index) i: u32) -> Vertex {
    let p = vec2f(f32(i & 1u), f32(i >> 1u)) * 2.;
    return Vertex(vec4f(p * 2. - 1., 0., 1.), vec2f(p.x, 1. - p.y));
}
fn tap(uv: vec2f) -> vec3f { return textureSampleLevel(scene, linear_sampler, uv, 0.).rgb; }
// Only light brighter than display white glows, so covers and text stay crisp.
fn bright(c: vec3f) -> vec3f {
    let peak = max(max(c.r, c.g), c.b);
    return min(c * smoothstep(.8, 1.8, peak), vec3f(12.));
}
@fragment fn first(v: Vertex) -> @location(0) vec4f {
    // Every pixel counts once, whether this is two or four times smaller.
    let s = .25 * vec2f(dpdx(v.uv.x), abs(dpdy(v.uv.y)));
    return vec4f(.25 * (bright(tap(v.uv + s)) + bright(tap(v.uv - s))
        + bright(tap(v.uv + s * vec2f(1., -1.))) + bright(tap(v.uv - s * vec2f(1., -1.)))), 1.);
}
@fragment fn down(v: Vertex) -> @location(0) vec4f {
    let s = 1. / vec2f(textureDimensions(scene));
    return vec4f(.5 * tap(v.uv) + .125 * (tap(v.uv + s) + tap(v.uv - s)
        + tap(v.uv + s * vec2f(1., -1.)) + tap(v.uv - s * vec2f(1., -1.))), 1.);
}
// Blended additively onto the next larger level.
@fragment fn up(v: Vertex) -> @location(0) vec4f {
    // Four looks between the texels spread about as wide as nine on them.
    let s = .75 / vec2f(textureDimensions(scene));
    return vec4f(.25 * (tap(v.uv + s) + tap(v.uv - s) + tap(v.uv + s * vec2f(1., -1.)) + tap(v.uv - s * vec2f(1., -1.))), 1.);
}
// Identity up to the knee, then a soft shoulder that drifts towards white.
fn display(c: vec3f) -> vec3f {
    let peak = max(max(c.r, c.g), c.b);
    let knee = .75;
    if peak <= knee { return c; }
    // Like film, each channel saturates on its own: orange turns yellow, then white.
    let film = 1. - exp(-c * 1.25);
    let scaled = c * (knee + (1. - knee) * (1. - exp(-(peak - knee) / (1. - knee)))) / peak;
    return mix(scaled, max(film, scaled), smoothstep(knee, 1.6, peak));
}
@fragment fn finish(v: Vertex) -> @location(0) vec4f {
    var c = max(tap(v.uv) + textureSampleLevel(bloom, linear_sampler, v.uv, 0.).rgb * frame.bloom, vec3f(0.));
    c = display(c);
    // Break up banding in dark gradients.
    let n = fract(52.9829189 * fract(dot(v.pos.xy, vec2f(.06711056, .00583715))));
    if frame.encode <= 0. {
        // One step of the display, seen from linear light.
        let one = max(2.25 * sqrt(c), vec3f(.0774));
        return belviz_hud(v.pos.xy, vec4f(clamp(c + (n - .5) / 255. * one, vec3f(0.), vec3f(1.)), 1.));
    }
    var s = select(1.055 * pow(c, vec3f(1. / 2.4)) - .055, c * 12.92, c <= vec3f(.0031308));
    s = clamp(s + (n - .5) / 255., vec3f(0.), vec3f(1.));
    return belviz_hud(v.pos.xy, vec4f(s, 1.));
}
