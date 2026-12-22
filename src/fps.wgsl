// 3x5 glyphs, rows packed from top to bottom. Draw only on the display target.
fn belviz_hud(pixel:vec2f, color:vec4f) -> vec4f {
    if frame.hud_scale <= 0.0 { return color; }
    let pos = pixel / frame.hud_scale - 4.0;
    if any(pos < vec2f(0.0)) || any(pos >= vec2f(39.,9.)) { return color; }
    let bg = vec4f(color.rgb * 0.16 + vec3f(0.004,0.008,0.014),1.);
    let p = pos - 2.0;
    if any(p < vec2f(0.0)) || any(p >= vec2f(35.,5.)) { return bg; }
    let x = u32(p.x);
    if x%4u == 3u { return bg; }
    let n = u32(clamp(round(frame.fps*10.),0.,9999.));
    var glyphs = array<u32,15>(
        0x7b6fu,0x2c97u,0x73e7u,0x73cfu,0x5bc9u,
        0x79cfu,0x79efu,0x7249u,0x7befu,0x7bcfu,
        0x0002u,0x79a4u,0x7be4u,0x79cfu,0u);
    var text = array<u32,9>(select(14u,n/1000u,n>=1000u),
        select(14u,n/100u%10u,n>=100u),n/10u%10u,10u,n%10u,14u,11u,12u,13u);
    let bit = 14u - (u32(p.y)*3u + x%4u);
    let ink = select(vec4f(0.36,1.,0.78,1.),vec4f(1.),x<20u);
    return select(bg,ink,(glyphs[text[x/4u]] & (1u<<bit)) != 0u);
}
