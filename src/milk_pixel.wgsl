fn md_div(a:f32,b:f32)->f32{
    if abs(b)<0.000001 { return 0.; }
    return a/b;
}
fn md_pow(a:f32,b:f32)->f32{
    if a==0. {return select(0.,1.,b==0.);}
    let mag=pow(abs(a),b);
    return select(mag,-mag,a<0. && abs(b%2.)==1.);
}
fn belviz_vertex(point:vec4f,initial:vec4f)->vec2f{
    let aspect=frame.size/max(frame.size.x,frame.size.y);
    let pos=point.xy;
    let centered=pos*aspect;
    let uv=.5+centered*.5;
    let md_rad=point.z;
    let md_ang=point.w;
    // BODY
    let pivot=vec2f(md_cx,md_cy);
    let power=pow(max(md_zoomexp,0.),2.*md_rad-1.);
    let zoom=1./max(pow(max(md_zoom,0.),power),1e-10);
    let stretch=vec2f(md_sx,md_sy);
    var p=(centered*.5*zoom+.5-pivot)/select(stretch,vec2f(1e-10),stretch==vec2f(0.))+pivot;
    let t=frame.time*frame.fx[4].x;
    let k=vec4f(11.68,8.77,10.54,11.49)+vec4f(4.,3.,3.,4.)*cos(t*vec4f(1.413,1.113,1.233,.933)+vec4f(10.,7.,3.,5.));
    let f=md_div(1.,frame.fx[4].y);
    p+=md_warp*.0035*vec2f(sin(t*.333+f*(pos.x*k.x-pos.y*k.w)),cos(t*.375-f*(pos.x*k.z+pos.y*k.y)));
    p+=md_warp*.0035*vec2f(cos(t*.753-f*(pos.x*k.y-pos.y*k.z)),sin(t*.825+f*(pos.x*k.x+pos.y*k.w)));
    p-=pivot;
    let c=cos(md_rot);
    let s=sin(md_rot);
    p=mat2x2f(c,s,-s,c)*p+pivot-vec2f(md_dx,md_dy);
    return .5+(p-.5)*(1./aspect);
}

fn belviz_coord(screen:vec2f)->vec2f{
    let pos=screen*2.-1.;
    let c=pos*(frame.size/max(frame.size.x,frame.size.y));
    let r=length(c);
    return belviz_vertex(vec4f(pos,r,-atan2(c.y,select(c.x,1.,r==0.))),vec4f(0.));
}
