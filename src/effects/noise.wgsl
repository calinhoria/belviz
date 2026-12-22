// Tileable gradient noise with its analytic gradient: (value, d/dx, d/dy, 1).
const CELLS: i32 = 32;
fn gradient(c: vec2i) -> vec2f {
    let w = ((c % CELLS) + CELLS) % CELLS;
    var h = u32(w.x) * 374761393u + u32(w.y) * 668265263u + 1274126177u;
    h = (h ^ (h >> 13u)) * 1274126177u;
    h = h ^ (h >> 16u);
    let a = f32(h & 65535u) / 65536. * 6.28318530718;
    return vec2f(cos(a), sin(a));
}
@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    return vec4f(f32(i & 1u) * 4. - 1., f32(i >> 1u) * 4. - 1., 0., 1.);
}
@fragment fn fs(@builtin(position) pos: vec4f) -> @location(0) vec4f {
    let p = pos.xy / SIDE * f32(CELLS);
    let i = vec2i(floor(p)); let f = fract(p);
    let u = f * f * f * (f * (f * 6. - 15.) + 10.);
    let du = 30. * f * f * (f * (f - 2.) + 1.);
    let ga = gradient(i); let gb = gradient(i + vec2i(1, 0));
    let gc = gradient(i + vec2i(0, 1)); let gd = gradient(i + vec2i(1, 1));
    let a = dot(ga, f); let b = dot(gb, f - vec2f(1., 0.));
    let c = dot(gc, f - vec2f(0., 1.)); let d = dot(gd, f - vec2f(1., 1.));
    let k = a - b - c + d;
    let value = a + u.x * (b - a) + u.y * (c - a) + u.x * u.y * k;
    let slope = ga + u.x * (gb - ga) + u.y * (gc - ga) + u.x * u.y * (ga - gb - gc + gd)
        + du * (u.yx * k + vec2f(b, c) - a);
    return vec4f(value, slope, 1.) * vec4f(1.5, 1.5, 1.5, 1.);
}
