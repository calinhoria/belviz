struct Spark {
    @builtin(position) pos:vec4f,
    @location(0) local:vec2f,
    @location(1) dims:vec2f,
    @location(2) tint:vec3f,
}
@vertex fn vertex(@builtin(vertex_index) v:u32,@location(0) pv:vec4f,
    @location(1) life:vec4f,@location(2) light:vec4f)->Spark {
    if life.x>=life.y || life.z<=0. {
        return Spark(vec4f(2.,2.,0.,1.),vec2f(0.),vec2f(0.),vec3f(0.));
    }
    let tail=pv.zw*life.w*frame.size.y;
    let len=length(tail);
    let axis=select(vec2f(1.,0.),tail/max(.0001,len),len>.0001);
    let pad=life.z*3.;
    let local=vec2f(select(-len-pad,pad,v==1u||v==4u||v==5u),select(-pad,pad,v==2u||v==3u||v==5u));
    let offset=axis*local.x+vec2f(-axis.y,axis.x)*local.y;
    let clip=(pv.xy+offset/frame.size)*vec2f(2.,-2.)+vec2f(-1.,1.);
    return Spark(vec4f(clip,0.,1.),local,vec2f(len,life.z),light.rgb);
}
fn glow(s:Spark)->vec4f{
    let along=clamp(s.local.x,-s.dims.x,0.);
    let d=(s.local-vec2f(along,0.))/max(.01,s.dims.y);
    let taper=1.+along/max(.001,s.dims.x);
    let r2=dot(d,d);
    let intensity=(exp(-3.*r2)+.13*exp(-.65*r2))*taper;
    return vec4f(s.tint*intensity,0.);
}
@fragment fn direct(s:Spark)->@location(0) vec4f{return display_ink(s.pos.xy,glow(s));}
// Shape of the particles, for effects applied to them.
@fragment fn mask(s:Spark)->@location(0) vec4f {
    let c=glow(s).rgb;
    return vec4f(0.,0.,0.,clamp(max(max(c.r,c.g),c.b),0.,1.));
}
struct Output { @location(0) display:vec4f,@location(1) history:vec4f }
@fragment fn feedback(s:Spark)->Output {
    let c=glow(s);
    return Output(display_ink(s.pos.xy,c),c);
}
