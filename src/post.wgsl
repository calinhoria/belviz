struct Params {
    bloom:f32, threshold:f32, radius:f32, blur:f32,
    aberration:f32, vignette:f32, exposure:f32, contrast:f32,
    saturation:f32, gamma:f32, red:f32, green:f32,
    blue:f32, pad:f32, fps:f32, hud_scale:f32,
}
@group(0) @binding(0) var<uniform> frame:Params;
@group(0) @binding(1) var linear_sampler:sampler;
@group(0) @binding(2) var scene:texture_2d<f32>;
@group(0) @binding(3) var glow:texture_2d<f32>;
struct Vertex { @builtin(position) pos:vec4f, @location(0) uv:vec2f }
@vertex fn vs(@builtin(vertex_index) i:u32)->Vertex{
    let p=vec2f(f32(i&1u),f32(i>>1u))*2.;
    return Vertex(vec4f(p*2.-1.,0.,1.),vec2f(p.x,1.-p.y));
}
fn sample_scene(uv:vec2f)->vec3f {
    return textureSampleLevel(scene,linear_sampler,uv,0.).rgb;
}
fn tap(uv:vec2f,bright:bool)->vec3f {
    let c=max(sample_scene(uv),vec3f(0.));
    if !bright {return c;}
    let peak=max(max(c.r,c.g),c.b);
    return c*max(peak-max(frame.threshold,0.),0.)/max(peak,.00001);
}
fn gaussian(uv:vec2f,axis:vec2f,bright:bool)->vec4f {
    let step_uv=axis/vec2f(textureDimensions(scene));
    var sum=tap(uv,bright)*.227027;
    var weights=array<f32,4>(.194594595,.121621622,.054054054,.016216216);
    for(var i=1;i<=4;i++){
        let delta=step_uv*f32(i);
        let w=weights[i-1];
        sum+=(tap(uv+delta,bright)+tap(uv-delta,bright))*w;
    }
    return vec4f(sum,1.);
}
@fragment fn bloom_x(v:Vertex)->@location(0) vec4f{
    return gaussian(v.uv,vec2f(max(frame.radius,0.)*.25,0.),true);
}
@fragment fn bloom_y(v:Vertex)->@location(0) vec4f{
    return gaussian(v.uv,vec2f(0.,max(frame.radius,0.)*.125),false);
}
@fragment fn blur_x(v:Vertex)->@location(0) vec4f{
    return gaussian(v.uv,vec2f(frame.blur*.25,0.),false);
}
@fragment fn blur_y(v:Vertex)->@location(0) vec4f{
    return gaussian(v.uv,vec2f(0.,frame.blur*.25),false);
}
@fragment fn composite(v:Vertex)->@location(0) vec4f{
    let p=v.uv*2.-1.;
    var c=sample_scene(v.uv);
    if frame.aberration!=0. {
        let shift=p*frame.aberration/vec2f(textureDimensions(scene));
        c=vec3f(sample_scene(v.uv+shift).r,c.g,sample_scene(v.uv-shift).b);
    }
    if frame.bloom>0. {c+=textureSampleLevel(glow,linear_sampler,v.uv,0.).rgb*frame.bloom;}
    c*=exp2(clamp(frame.exposure,-12.,12.))*max(vec3f(frame.red,frame.green,frame.blue),vec3f(0.));
    let luma=dot(c,vec3f(.2126,.7152,.0722));
    c=mix(vec3f(luma),c,max(frame.saturation,0.));
    c=(c-.18)*max(frame.contrast,0.)+.18;
    c*=1.-clamp(frame.vignette,0.,1.)*smoothstep(.15,1.8,dot(p,p));
    c=max(c,vec3f(0.));
    if frame.gamma!=1. {c=pow(c,vec3f(1./clamp(frame.gamma,.1,10.)));}
    return belviz_hud(v.pos.xy,vec4f(c,1.));
}
