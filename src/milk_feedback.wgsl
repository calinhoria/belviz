@group(0) @binding(1) var history:texture_2d<f32>;
@group(0) @binding(2) var linear_sampler:sampler;
struct Output { @location(0) display:vec4f,@location(1) history:vec4f }
@fragment fn fs(v:MeshPoint)->Output {
    let half_pixel=.5/frame.size;
    let uv=select(clamp(v.coord,half_pixel,1.-half_pixel),v.coord,frame.fx[2].z>.0001);
    let prior=textureSampleLevel(history,linear_sampler,uv,0.).rgb;
    let rgb=max(visualize(v.pos.xy/frame.size),prior*frame.retention);
    let c=vec4f(rgb,1.);
    return Output(belviz_hud(v.pos.xy,c),c);
}
