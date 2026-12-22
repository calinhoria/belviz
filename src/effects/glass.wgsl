// Glass: a solid, clear body with rounded edges. The component itself is not drawn, so
// what is behind it shows through, bent twice: on the way in and on the way out.
// Rounded profile, two-surface bending and layered highlights follow the model of
// ybouane/liquidglass (MIT).
fn effect_state(uv: vec2f) -> vec4f { return edge_state(uv, fx.bevel); }
// A studio: dim room, a large window above on the left, a strip light below on the right.
fn room(r: vec3f) -> vec3f {
    let up = -r.y;
    var c = mix(vec3f(.02, .025, .035), vec3f(.20, .24, .30), smoothstep(-.3, 1., up));
    let drift = .12 * sin(fx.time * .35);
    let p = vec2f(r.x * .8 - r.y * .6, r.x * .6 + r.y * .8) + vec2f(drift, 0.);
    c += vec3f(1.5, 1.55, 1.6) * smoothstep(.55, .72, -p.y) * smoothstep(.62, .45, abs(p.x));
    c += vec3f(.75, .68, .60) * smoothstep(.74, .84, p.y) * smoothstep(.5, .3, abs(p.x));
    return c;
}
// Frosting blurs what is seen through the glass.
fn through(uv: vec2f, blur: f32) -> vec3f {
    if blur <= .0002 { return below(uv); }
    var c = vec3f(0.);
    for (var i = 0; i < 12; i++) { c += below(uv + spot(i, 12) * squash() * blur); }
    return c / 12.;
}
fn effect(uv: vec2f) -> vec4f {
    var mask = 1.;
    var t = vec2f(0.);
    var own = vec3f(1.);
    var shadow = 0.;
    var body_form = vec4f(0.);
    if fx.attached > 0. {
        let m = textureSampleLevel(fx_mask, fx_clamp, uv, 0.);
        mask = m.a;
        let s = prev(uv - vec2f(.3, 1.) * squash() * widths(fx.bevel).x * .6).r;
        shadow = .45 * smoothstep(0., .9, s) * (1. - mask);
        if mask <= .002 { return vec4f(0., 0., 0., shadow); }
        own = m.rgb / mask;
        body_form = solid(uv);
        if body_form.x > .5 { t = body_form.xy - 2.; } else { t = tilt(uv, fx.bevel); }
    }
    let p = place(uv) / fx.scale;
    t += curl(p * 7. + fx.time * .06) * .09 * fx.ripples;
    t *= min(1., .985 / max(length(t), .0001));
    let n = vec3f(t, sqrt(1. - dot(t, t)));
    let steep = 1. - n.z;

    // In and out of a rounded body: gentle inside, strong close to the edge.
    let is_solid = body_form.x > .5;
    var bend = -n.xy * squash() * (.018 + .05 * fx.bevel) * fx.refraction * (1. + 1.6 * steep);
    if is_solid { bend = body_form.zw * squash() * .20 * fx.refraction; }
    let split = .16 * fx.dispersion;
    let blur = .014 * fx.frost;
    var back = vec3f(through(uv + bend * (1. - split), blur).r,
        through(uv + bend, blur).g, through(uv + bend * (1. + split), blur).b);

    // Color is absorbed along the way, more where the glass is thicker to look through.
    let dye = mix(vec3f(1.), own, fx.own_color) * mix(vec3f(1.), fx.tint.rgb, fx.color_amount);
    let body = mix(fx.tint.rgb, own, min(1., fx.own_color * 1.6));
    back *= pow(max(dye, vec3f(.02)), vec3f(.75 + .9 * steep)) * (1. - .30 * steep);

    if fx.attached > 0. && fx.fill > 0. {
        // The component inside the glass, bent like everything else.
        let inner = textureSampleLevel(fx_mask, fx_clamp, uv + bend * .5, 0.);
        let solid = select(own, inner.rgb / max(inner.a, .01), inner.a > .5);
        back = mix(back, solid * (1. - .25 * steep), fx.fill);
    }
    let shine = fx.shine * (1. + .6 * fx.level);
    let fresnel = .04 + .96 * pow(steep, 3.);
    let r = reflect(vec3f(0., 0., -1.), n);
    var light = room(r) * (fresnel + .28 * smoothstep(.01, .25, steep));
    if is_solid {
        // The faces behind, lit by the same room.
        let z = sqrt(max(1. - dot(body_form.zw, body_form.zw), 0.));
        light += mix(vec3f(1.), body, .5) * room(vec3f(body_form.zw, z)) * .30;
    }
    // Crisp sparks where the edge faces the lights, and light gathered on the far side.
    let key = normalize(vec3f(-.45, -.80, .55));
    let half_key = normalize(key + vec3f(0., 0., 1.));
    light += vec3f(1.3) * pow(max(dot(n, half_key), 0.), 90.) * smoothstep(.03, .2, steep);
    let far = max(dot(n.xy, vec2f(.45, .80)), 0.);
    light += body * .85 * pow(far, 2.5);
    // The edge itself catches light all around.
    light += mix(vec3f(1.), body, .6) * .42 * pow(steep, 1.5);
    // A thin body of color, so that it stays visible over black.
    light += body * (.05 + .12 * steep) * (1. - fx.fill);
    let color = (back + light * shine) * fx.intensity;
    return vec4f(color * mask, mask + shadow);
}
