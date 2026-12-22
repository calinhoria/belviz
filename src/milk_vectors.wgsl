// Reconstruct the previous triangle's UV at a grid point without a full-size UV texture.
fn previous_uv(p:vec2f)->vec2f {
    let grid=vec2f(32.,24.);
    let cell=floor(p*grid);
    let high=dot(fract(p*grid),vec2f(1.))>1.;
    let anchor=cell+select(vec2f(0.),vec2f(1.),high);
    let dir=select(1.,-1.,high);
    let t=(p*grid-anchor)*dir;
    return (1.-t.x-t.y)*previous_vertex(anchor/grid)
        +t.x*previous_vertex((anchor+vec2f(dir,0.))/grid)
        +t.y*previous_vertex((anchor+vec2f(0.,dir))/grid);
}
@vertex fn vertex(@builtin(vertex_index) i:u32,@builtin(instance_index) index:u32)->@builtin(position) vec4f{
    let counts=clamp(frame.fx[5].xy,vec2f(1.),vec2f(64.,48.));
    let cols=u32(counts.x);
    let p=(vec2f(f32(index%cols),f32(index/cols))+.25)/(counts-.75)+frame.fx[5].zw*vec2f(1.,-1.);
    if any(p<=vec2f(0.0001)) || any(p>=vec2f(.9999)){return vec4f(2.,2.,0.,1.);}
    var delta=(previous_uv(p)-p)*frame.fx[4].z;
    let shortest=length(1./frame.size);
    let len=length(delta);
    if len<1e-8 {delta=vec2f(shortest);}
    else if len<shortest {delta*=shortest/len;}
    let axis=normalize(delta*frame.size);
    let end=select(p,p+delta,i==1u||i==4u||i==5u);
    let xy=end+vec2f(-axis.y,axis.x)*select(-.5,.5,i==2u||i==3u||i==5u)/frame.size;
    return vec4f(xy*vec2f(2.,-2.)+vec2f(-1.,1.),0.,1.);
}
@fragment fn direct()->@location(0) vec4f {
    return clamp(vec4f(frame.fx[6].rgb,frame.fx[4].w),vec4f(0.),vec4f(1.));
}
