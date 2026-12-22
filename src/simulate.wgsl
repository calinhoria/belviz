struct Emitter {
    origin_speed_gravity:vec4f,
    turbulence_angle_spread_life:vec4f,
    size_trail_light_aspect:vec4f,
    first_count_dt_time:vec4f,
    start:vec4f, end:vec4f,
    drag_hue_ball_twinkle:vec4f,
}
struct Particle {
    position_velocity:vec4f,
    age_life_size_trail:vec4f,
    radiance:vec4f,
}
@group(0) @binding(0) var<uniform> e:Emitter;
@group(0) @binding(1) var<storage,read_write> particles:array<Particle>;
fn hash(x:u32)->f32{
    var h=x*747796405u+2891336453u;
    h=((h>>((h>>28u)+4u))^h)*277803737u;
    return f32((h>>22u)^h)/4294967296.;
}
// Turned round the grey axis, `h` in whole turns.
fn turned(c:vec3f,h:f32)->vec3f{
    if h==0.{return c;}
    let a=h*6.2831853;
    let k=vec3f(.57735027);
    return max(vec3f(0.),c*cos(a)+cross(k,c)*sin(a)+k*dot(k,c)*(1.-cos(a)));
}
@compute @workgroup_size(64)
fn simulate(@builtin(global_invocation_id) id:vec3u){
    let i=id.x;
    let capacity=arrayLength(&particles);
    if i>=capacity{return;}
    let clock=e.first_count_dt_time;
    let dt=clock.z;
    let style=e.size_trail_light_aspect;
    let motion=e.turbulence_angle_spread_life;
    let origin=e.origin_speed_gravity;
    let more=e.drag_hue_ball_twinkle;
    var p=particles[i];
    let spawn=(i+capacity-u32(clock.x))%capacity<u32(clock.y);
    if spawn {
        let seed=i*17u+bitcast<u32>(clock.w);
        let a=motion.y+(hash(seed)-.5)*motion.z;
        let h=hash(seed+1u);
        let side=2.*h-1.;
        let fast=mix(.4+.6*h,sqrt(max(0.,1.-side*side))*(.92+.08*hash(seed+3u)),clamp(more.z,0.,1.));
        let v=vec2f(sin(a),-cos(a))*origin.z*fast;
        p.radiance.w=more.y;
        p.position_velocity=vec4f(origin.xy,v);
        p.age_life_size_trail=vec4f(0.,max(.01,motion.w)*(.7+.3*hash(seed+2u)),0.,0.);
    } else {
        if p.age_life_size_trail.x>=p.age_life_size_trail.y{return;}
        let xy=p.position_velocity.xy;
        let phase=clock.w*2.+hash(i)*6.283185;
        let flow=sin(xy.yx*12.+vec2f(phase,-phase));
        let acc=flow*motion.x+vec2f(0.,origin.w);
        let velocity=p.position_velocity.zw;
        let delta=(velocity+.5*dt*acc)*dt;
        p.position_velocity=vec4f(xy+delta/vec2f(style.w,1.),(velocity+acc*dt)*exp(-max(0.,more.x)*dt));
        p.age_life_size_trail.x+=dt;
    }
    let age=clamp(p.age_life_size_trail.x/p.age_life_size_trail.y,0.,1.);
    p.age_life_size_trail.z=clamp(style.x,0.,64.);
    p.age_life_size_trail.w=clamp(style.y,0.,min(.5,p.age_life_size_trail.x));
    var light=clamp(style.z,0.,16.)*(1.-age);
    if more.w>0. {
        let flick=hash(i*31u+u32(max(0.,clock.w)*20.));
        light*=mix(1.,step(.45,flick)*1.8,clamp(more.w,0.,1.)*smoothstep(.4,.65,age));
    }
    p.radiance=vec4f(turned(mix(e.start.rgb,e.end.rgb,age),p.radiance.w)*light,p.radiance.w);
    particles[i]=p;
}
