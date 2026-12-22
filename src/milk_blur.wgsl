@group(0) @binding(3) var source_image:texture_2d<f32>;
@group(0) @binding(1) var linear_filter:sampler;
@group(0) @binding(2) var<uniform> settings:vec4f;
struct Vertex { @builtin(position) pos:vec4f, @location(0) uv:vec2f }
@vertex fn blur_vs(@builtin(vertex_index) i:u32)->Vertex {
    let v=vec2f(f32(i&1u),f32(i>>1u))*2.;
    return Vertex(vec4f(v*2.-1.,0.,1.),vec2f(v.x,1.-v.y));
}
@fragment fn fs(v:Vertex)->@location(0) vec4f {
    let vertical=settings.x>0.;
    let axis=select(vec2f(1.,0.),vec2f(0.,1.),vertical)/vec2f(textureDimensions(source_image));
    var sum=vec3f(0.);
    if vertical {
        // projectM Blur2: two paired taps on either side of the center.
        let w=vec2f(select(13.7,14.2,settings.x==2.),4.1);
        let d=vec2f(12.8/w.x,2.+2./4.1);
        for(var i=0;i<2;i++){
            let delta=axis*select(-1.,1.,i==1);
            sum+=(textureSampleLevel(source_image,linear_filter,v.uv+delta*d.x,0.).rgb*w.x
                +textureSampleLevel(source_image,linear_filter,v.uv+delta*d.y,0.).rgb*w.y)*.5/(w.x+w.y);
        }
        let edge=sqrt(max(0.,min(min(v.uv.x,v.uv.y),1.-max(v.uv.x,v.uv.y))));
        let darken=select(settings.w,frame.blur[1].z,settings.x==2. && settings.y==0.);
        let fade=1.-darken+darken*clamp(edge*5.,0.,1.);
        if settings.x==1. {sum=clamp(sum,vec3f(settings.y),vec3f(settings.z));}
        sum*=fade;
    } else {
        // projectM Blur1: four paired taps with the original Gaussian weights.
        let w=vec4f(7.8,6.4,3.1,1.0);
        // Original .belviz exports used two pairs. Blur1FragmentShaderGlsl330
        // samples all four on each side for direct MilkDrop playback.
        let taps=select(4,8,settings.x<0.);
        let d=vec4f(7.6/7.8,2.+5.8/6.4,4.+2.4/3.1,6.6);
        for(var i=0;i<taps;i++){
            let delta=axis*select(-1.,1.,(i&1)==1);
            sum+=textureSampleLevel(source_image,linear_filter,v.uv+delta*d[i/2],0.).rgb*w[i/2];
        }
        sum*=.5/(7.8+6.4+3.1+1.0);
        if settings.x<0. {
            var parent=vec2f(0.,1.);
            var bounds=frame.blur[0].xy;
            if settings.y==1. {parent=bounds; bounds=frame.blur[0].zw;}
            if settings.y==2. {parent=frame.blur[0].zw; bounds=frame.blur[1].xy;}
            sum=(sum*(parent.y-parent.x)+(parent.x-bounds.x))/max(1e-8,bounds.y-bounds.x);
        }
    }
    return vec4f(sum,1.);
}
