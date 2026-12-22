struct Output {
    @location(0) display: vec4f,
    @location(1) next_frame: vec4f,
}
@fragment fn fs(v:MeshPoint)->Output {
    let uv=v.pos.xy/frame.size;
    // The imported shader controls decay itself.
    let old=md_run(v.coord,uv);
    let color=vec4f(max(visualize(uv),old),1.);
    return Output(belviz_hud(v.pos.xy,color),color);
}
