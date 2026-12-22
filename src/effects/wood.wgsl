// Varnished wood: a photo of real timber, fibres that catch the light along the grain
// (after Marschner et al. 2005, "Finished Wood") and a clear coat reflecting the studio.
fn effect_state(uv: vec2f) -> vec4f { return edge_state(uv, fx.bevel); }
// One tile of the photo, in screen heights.
const TILE: f32 = .62;
fn timber(at: vec2f, lod: f32) -> vec3f {
    let kind = i32(clamp(fx.timber, 0., 2.) + .5);
    return textureSampleLevel(fx_wood, fx_repeat, at / TILE, kind, lod).rgb;
}
fn gray(c: vec3f) -> f32 { return dot(c, vec3f(.2126, .7152, .0722)); }
fn effect(uv: vec2f) -> vec4f {
    let s = surface(uv, fx.bevel, fx.direction);
    if s.mask <= .002 { return vec4f(0., 0., 0., s.shadow); }
    let at = s.skin / fx.scale;
    let lod = max(log2(1024. / (TILE * fx.scale * frame.size.y)), 0.);
    let photo = timber(at, lod);
    let mean = timber(at, 9.);
    var wood = max(mix(mean, photo, fx.grain), vec3f(.002));
    let detail = gray(photo) / max(gray(mean), .001) - 1.;
    // Pores are darker and lie deeper.
    let e = TILE / 700.;
    let dx = gray(timber(at + vec2f(e, 0.), lod)) - gray(timber(at - vec2f(e, 0.), lod));
    let dy = gray(timber(at + vec2f(0., e), lod)) - gray(timber(at - vec2f(0., e), lod));
    let across = normalize(cross(s.normal, s.tangent));
    let bump = (s.tangent * dx + across * dy) / max(gray(mean), .01) * .14 * fx.grain;
    let n = normalize(s.normal - bump);
    wood *= fx.tint.rgb;
    wood = mix(wood, s.own * gray(wood) / max(gray(mean), .01) * .6, fx.own_color);

    let eye = viewer(uv);
    let key = normalize(vec3f(-.45, -.70, .62));
    let lit = max(dot(n, key), 0.);
    var color = wood * (studio(n, 1.) * 1.15 + .75 * lit);
    // Fibres shine in a band that shifts with the waves of the grain.
    let fibre = normalize(s.tangent + s.normal * detail * .30);
    let lean = dot(fibre, normalize(key + eye));
    color += wood * 1.1 * lit * exp(-pow((lean + .12) / .20, 2.)) * fx.grain;
    // Clear coat: smoother than the wood below it.
    let coat = normalize(mix(n, s.normal, .35 + .6 * fx.varnish));
    let r = reflect(-eye, coat);
    let facing = clamp(dot(coat, eye), 0., 1.);
    let fresnel = .04 + .55 * pow(1. - facing, 5.);
    let rough = mix(.75, .10, fx.varnish);
    let gloss = min(studio(r, rough), vec3f(12.)) * mix(.35, 1.5, fx.varnish);
    color = color * (1. - fresnel) + gloss * fresnel * fx.shine * (1. + .35 * fx.level);
    return vec4f(color * fx.intensity * s.mask, s.mask + s.shadow);
}
