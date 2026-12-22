// Shared helpers for every effect. Colours are linear and may exceed 1 (HDR).
@group(0) @binding(1) var<uniform> fx: Fx;
@group(0) @binding(2) var fx_clamp: sampler;
@group(0) @binding(3) var fx_repeat: sampler;
@group(0) @binding(4) var fx_below: texture_2d<f32>;
@group(0) @binding(5) var fx_mask: texture_2d<f32>;
@group(0) @binding(6) var fx_prev: texture_2d<f32>;
@group(0) @binding(7) var fx_noise: texture_2d<f32>;
@group(0) @binding(8) var fx_form: texture_2d<f32>;
@group(0) @binding(9) var fx_skin: texture_2d<f32>;
@group(0) @binding(10) var fx_studio: texture_2d<f32>;
@group(0) @binding(11) var fx_wood: texture_2d_array<f32>;

const TAU: f32 = 6.28318530718;
const PI: f32 = 3.14159265359;

// The picture under this effect.
fn below(uv: vec2f) -> vec3f { return textureSampleLevel(fx_below, fx_clamp, uv, 0.).rgb; }
// Shape of the components in apply_to, whatever they are. Always 0 when fx.attached is 0.
fn media(uv: vec2f) -> f32 {
    if any(uv < vec2f(0.)) || any(uv > vec2f(1.)) { return 0.; }
    return textureSampleLevel(fx_mask, fx_clamp, uv, 0.).a;
}
// Surface of a sphere, cube or prism: x and y of where it faces, then x and y of the
// direction light comes from through it. All 0 when there is no solid here.
fn solid(uv: vec2f) -> vec4f {
    let size = textureDimensions(fx_form);
    if size.x < 2u { return vec4f(0.); }
    return textureLoad(fx_form, min(vec2u(max(uv, vec2f(0.)) * vec2f(size)), size - 1u), 0);
}
// Persistent state written by effect_state().
fn prev(uv: vec2f) -> vec4f { return textureSampleLevel(fx_prev, fx_clamp, uv, 0.); }
// What effect_still() drew: once, and again only when the layers or the settings change.
fn still(uv: vec2f) -> vec4f { return textureSampleLevel(fx_skin, fx_clamp, uv, 0.); }
// Whether slow things are worked out again here: once in four frames, in blocks, so that
// neighbours do the same work. `count` is what `turn` gave the last time, 0 at the start.
fn due(uv: vec2f, count: f32) -> bool {
    let block = vec2u(uv * vec2f(textureDimensions(fx_prev)) / 8.);
    return count < .5 || u32(count + .5) % 4u == (block.x + 2u * block.y) % 4u;
}
fn turn(count: f32) -> f32 { return f32(u32(count + .5) % 4u + 1u); }
// Height-relative position: x is 0 in the middle, y is 0 at the bottom and 1 at the top.
fn place(uv: vec2f) -> vec2f { return vec2f((uv.x - .5) * frame.size.x / frame.size.y, 1. - uv.y); }
fn unplace(p: vec2f) -> vec2f { return vec2f(p.x * frame.size.y / frame.size.x + .5, 1. - p.y); }

fn hash1(p: vec2f) -> f32 {
    var q = fract(p.xyx * .1031);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}
fn hash3(p: vec2f) -> vec3f {
    var q = fract(p.xyx * vec3f(.1031, .1030, .0973));
    q += dot(q, q.yxz + 33.33);
    return fract((q.xxy + q.yzz) * q.zyx);
}
// Smooth gradient noise, about -1..1. One unit is one feature; repeats after 32.
fn noise(p: vec2f) -> f32 { return textureSampleLevel(fx_noise, fx_repeat, p / 32., 0.).x; }
// Divergence-free flow of the same noise: moves things without squeezing them.
fn curl(p: vec2f) -> vec2f {
    let g = textureSampleLevel(fx_noise, fx_repeat, p / 32., 0.).yz;
    return vec2f(g.y, -g.x);
}
fn fbm(p: vec2f) -> f32 {
    var q = p; var sum = 0.; var amp = .55;
    for (var i = 0; i < 5; i++) {
        sum += amp * noise(q);
        q = mat2x2f(1.6, 1.2, -1.2, 1.6) * q + vec2f(7.3, 3.1);
        amp *= .5;
    }
    return sum;
}
// Incandescent ramp built from any colour: deep when cool, near white when hot.
fn glow(color: vec3f, heat: f32) -> vec3f {
    let h = clamp(heat, 0., 1.);
    return pow(max(color, vec3f(.002)), vec3f(mix(2.0, .36, h)));
}
// Bright lines of light gathered by waves, about 0..1.
fn caustics(p: vec2f, t: f32) -> f32 {
    let q = p + curl(p * .7 + vec2f(t * .13, -t * .09)) * .22;
    let a = 1. - abs(noise(q * 1.9 + vec2f(t * .21, t * .12)));
    let b = 1. - abs(noise(q * 2.3 + vec2f(-t * .17, t * .19) + 9.));
    return pow(a, 9.) * .55 + pow(b, 9.) * .55 + pow(a * b, 12.) * 1.6;
}
// Light of any strength as the screen can show it: hot colours turn yellow, then white.
fn fx_display(c: vec3f) -> vec3f {
    let peak = max(max(c.r, c.g), c.b);
    if peak <= .6 { return c; }
    let film = 1. - exp(-c * 1.25);
    return mix(c * min(1., 1. / peak), max(film, c * min(1., .8 / peak)), smoothstep(.6, 1.6, peak));
}
