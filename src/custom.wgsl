@group(0) @binding(1) var previous:texture_2d<f32>;
@group(0) @binding(2) var linear_sampler:sampler;
struct Item {
    @builtin(position) pos:vec4f,
    @location(0) local:vec2f,
    @location(1) dims:vec4f,
    @location(2) style:vec4f,
    @location(3) start:vec4f,
    @location(4) end:vec4f,
    @location(5) border:vec4f,
    @location(6) tex:vec3f,
}
@vertex fn vertex(@builtin(vertex_index) index:u32,@location(0) geom:vec4f,
    @location(1) style:vec4f,@location(2) first:vec4f,@location(3) last:vec4f,
    @location(4) border:vec4f,@location(5) tex:vec4f)->Item{
    let v=index%6u;
    let corner=vec2f(select(-1.,1.,v==1u||v==4u||v==5u),select(-1.,1.,v==2u||v==3u||v==5u));
    let center=geom.xy*frame.size;
    var dims=vec4f(0.);
    var local=vec2f(0.);
    var pixel=center;
    if style.x>0. {
        let radius=max(geom.z*frame.size.y,0.);
        local=corner*(radius+style.y*.5+1.);
        dims=vec4f(radius,geom.w,center);
        pixel+=local;
    }else{
        // CustomWaveform applies inverse aspect in clip space. Both
        // increments use viewport width, even on a non-square viewport.
        let scale=max(frame.size,frame.size.yx);
        let copy=index/6u;
        let shift=vec2f(select(0.,.5,copy==1u||copy==2u),
                        select(0.,-.5*frame.size.y/frame.size.x,copy>=2u));
        pixel=(geom.xy-.5)*scale+.5*frame.size+shift;
        let delta=(geom.zw-geom.xy)*scale;
        let len=length(delta);
        let axis=select(vec2f(1.,0.),delta/max(len,.0001),len>.0001);
        let pad=style.y*.5+1.;
        local=corner*vec2f(.5*len+pad,pad)+vec2f(.5*len,0.);
        pixel+=axis*local.x+vec2f(-axis.y,axis.x)*local.y;
        dims.x=len;
    }
    let clip=pixel/frame.size*vec2f(2.,-2.)+vec2f(-1.,1.);
    return Item(vec4f(clip,0.,1.),local,dims,style,first,last,border,tex.xyz);
}
struct Output { @location(0) display:vec4f,@location(1) history:vec4f }
@fragment fn feedback(i:Item)->Output{
    var rgba=vec4f(0.);
    let w=i.style.y*.5;
    let p=i.local;
    if i.style.x>0. {
        let half_angle=3.14159265/i.style.x;
        let theta=atan2(p.x,-p.y)-i.dims.y;
        let angle=(fract(theta/(2.*half_angle))-.5)*2.*half_angle;
        let apothem=i.dims.x*cos(half_angle);
        let d=length(p)*cos(angle)-apothem;
        var fill=clamp(mix(i.start,i.end,clamp(1.+d/max(.001,apothem),0.,1.)),vec4f(0.),vec4f(1.));
        if i.style.w!=0. {
            // projectM: texture coordinates follow the polygon vertices, rotated by
            // tex_ang-ang, with u scaled by the aspect ratio and v flipped for the
            // top-left texture origin.
            let a=i.tex.x-(.78539816-i.dims.y);
            let q=vec2f(p.x,-p.y)/max(1.,2.*i.dims.x*i.tex.y);
            let m=vec2f(q.x*cos(a)-q.y*sin(a),q.x*sin(a)+q.y*cos(a));
            let uv=vec2f(.5+m.x*select(frame.size.y/frame.size.x,1.,i.tex.z>0.),.5-m.y);
            fill*=textureSampleLevel(previous,linear_sampler,uv,0.);
        }
        let edge=clamp(i.border,vec4f(0.),vec4f(1.));
        let ba=edge.a*clamp(w+.5-abs(d),0.,1.);
        let fa=fill.a*clamp(.5-d,0.,1.)*(1.-ba);
        rgba=vec4f(fill.rgb*fa+edge.rgb*ba,fa+ba);
    }else{
        let len=i.dims.x;
        let d=length(p-vec2f(clamp(p.x,0.,len),0.));
        let c=clamp(mix(i.start,i.end,clamp(p.x/max(.001,len),0.,1.)),vec4f(0.),vec4f(1.));
        let alpha=c.a*select(clamp(w+.5-d,0.,1.),1.-step(w,max(abs(p.x),abs(p.y))),i.style.w<0.);
        rgba=vec4f(c.rgb*alpha,alpha);
    }
    if i.style.z!=0. {rgba.a=0.;}
    return Output(display_ink(i.pos.xy,rgba),rgba);
}
