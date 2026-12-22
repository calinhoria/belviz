@fragment fn fs(@builtin(position) pixel:vec4f)->@location(0) vec4f {
    let uv=(pixel.xy+UV_OFFSET)/frame.size;
    let color=vec4f(max(md_run(uv,uv),vec3f(0.)),1.);
    return belviz_hud(pixel.xy,color);
}
