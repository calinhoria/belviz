struct Params { rect:vec4f, viewport:vec4f, tint:vec4f, corner:vec4f }
@group(0) @binding(0) var<uniform> item:Params;
@group(0) @binding(1) var pixels:texture_2d<f32>;
@group(0) @binding(2) var linear_sampler:sampler;
struct Vertex { @builtin(position) pos:vec4f, @location(0) uv:vec2f }
// `part` is a piece of the picture: left, top, right, bottom.
@vertex fn vs(@builtin(vertex_index) v:u32,@location(0) part:vec4f)->Vertex{
    let corner=vec2f(select(part.x,part.z,v==1u||v==4u||v==5u),select(part.y,part.w,v==2u||v==3u||v==5u));
    // Where that is, when only some of the picture is shown.
    let uv=select(clamp((corner-.5)/item.corner.yz+.5,vec2f(0.),vec2f(1.)),corner,item.corner.x<0.);
    let offset=(uv-.5)*item.rect.zw;
    let c=cos(item.viewport.z);
    let s=sin(item.viewport.z);
    let p=item.rect.xy+mat2x2f(c,s,-s,c)*offset/item.viewport.xy;
    return Vertex(vec4f(p*vec2f(2.,-2.)+vec2f(-1.,1.),0.,1.),uv);
}
@fragment fn fs(v:Vertex)->@location(0) vec4f{
    let size=abs(item.rect.zw);
    let round=item.corner.x*.5*min(size.x,size.y);
    let q=abs(v.uv-.5)*size-.5*size+round;
    let inside=select(1.,clamp(.5+round-length(max(q,vec2f(0.))),0.,1.),round>0.);
    var at=(v.uv-.5)*abs(item.corner.yz)+.5;
    var seen=1.;
    if item.corner.x<0. {
        // Text that scrolls: its start follows its end after a space. The step from one to the
        // other is in the middle of that space, where nothing is drawn.
        let way=-item.corner.x;
        let moved=item.corner.w;
        at.x=v.uv.x*item.corner.y+moved;
        if at.x>.5+.5*way { at.x-=way; }
        // It fades at the right, and at the left while it moves.
        let left=clamp(min(moved,way-moved)/item.corner.y,1e-5,.05);
        seen=smoothstep(0.,left,v.uv.x)*smoothstep(0.,.05,1.-v.uv.x)*select(0.,1.,at.x>=0.&&at.x<=1.);
        if item.corner.z<0. { seen=select(0.,1.,at.x>=0.&&at.x<=1.); }
    }
    let color=textureSampleBias(pixels,linear_sampler,at,-.6)*item.tint*vec4f(1.,1.,1.,inside*seen);
    let scale=item.viewport.w;
    return select(color,vec4f(0.),all(v.pos.xy>=vec2f(4.*scale))&&all(v.pos.xy<vec2f(43.,13.)*scale));
}
