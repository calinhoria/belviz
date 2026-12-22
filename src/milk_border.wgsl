@vertex fn vertex(@builtin(vertex_index) i:u32)->@builtin(position) vec4f {
    return vec4f(vec2f(f32(i&1u),f32(i>>1u))*4.-1.,0.,1.);
}
struct BorderOutput { @location(0) display:vec4f, @location(1) history:vec4f }
@fragment fn feedback(@builtin(position) p:vec4f)->BorderOutput{
    let dist=abs(2.*p.xy/frame.size-1.);
    let edge=1.-max(dist.x,dist.y);
    let widths=max(frame.fx[2].xy,vec2f(0.));
    var ink=vec4f(0.);
    if edge<widths.x { ink=frame.fx[0]; }
    else if edge<widths.x+widths.y { ink=frame.fx[1]; }
    else if frame.fx[2].w>0. {
        let aspect_y=min(frame.size.x,frame.size.y)/max(frame.size.x,frame.size.y);
        let diamond=dist.x/max(aspect_y,1e-6)+dist.y;
        ink.a=0.09375*max(0.,1.-20.*diamond);
    }
    ink=clamp(ink,vec4f(0.),vec4f(1.));
    return BorderOutput(display_ink(p.xy,ink),ink);
}
