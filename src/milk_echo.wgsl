@group(0) @binding(1) var current:texture_2d<f32>;
@group(0) @binding(2) var linear_sampler:sampler;
// Deterministic hue phases keep repeated captures of the same preset stable.
fn corner(i:f32)->vec3f {
    let rgb=.6+.3*sin(frame.time*vec3f(.429,.321,.387)+vec3f(3.,1.,6.)+i*vec3f(21.,13.,9.)+frame.comparison[2].wyz);
    return .5+.5*rgb/max(rgb.x,max(rgb.y,rgb.z));
}
fn md_run(screen:vec2f,original:vec2f)->vec3f{
    // projectM's classic echo/gamma quad extends half a pixel past the viewport.
    let pixel=screen*frame.size;
    let aspect=max(1.,frame.size.y/frame.size.x);
    let extent=(vec2f(1.)+1./frame.size)*vec2f(aspect,1.);
    let uv=(pixel*2./frame.size-1.)/extent*.5+.5;

    let echo=frame.fx[3];
    let orientation=u32(max(echo.z,0.))%4u;
    let flip=vec2f(select(1.,-1.,(orientation&1u)!=0u),select(1.,-1.,orientation>=2u));
    let zoom=clamp(echo.x,0.001,1000.);
    let gamma=clamp(echo.w,0.,8.);
    let reflected=.5+(uv-.5)*flip/zoom;
    var c=textureSampleLevel(current,linear_sampler,uv,0.).rgb;
    if echo.y>.001 {
        c=mix(c,textureSampleLevel(current,linear_sampler,reflected,0.).rgb,min(echo.y,1.));
    }
    let shade=mix(mix(corner(0.),corner(1.),uv.x),mix(corner(2.),corner(3.),uv.x),uv.y);
    c=clamp(c*shade*gamma,vec3f(0.),vec3f(1.));
    if frame.fx[7].x>0. { c=1.-(1.-c)*(1.-c); }
    if frame.fx[7].y>0. { c*=c; }
    if frame.fx[7].z>0. { c=2.*c*(1.-c); }
    if frame.fx[6].w>0. { c=1.-c; }
    return c;
}
