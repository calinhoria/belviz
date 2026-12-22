struct Vertex {
    @builtin(position) pos:vec4f,
    @location(0) offset:vec2f,
    @location(1) @interpolate(flat) index:u32,
}
@vertex fn vertex(@builtin(vertex_index) v:u32,@builtin(instance_index) index:u32)->Vertex {
    let shape=frame.shapes[index];
    let radius=shape.geometry.z*frame.size.y;
    let extent=max(radius,0.)*select(1.,1.04,shape.style.y<0.)+max(shape.style.x,0.)*.5+1.;
    let offset=extent*vec2f(select(-1.,1.,v==1u||v==4u||v==5u),select(-1.,1.,v==2u||v==3u||v==5u));
    let uv=shape.geometry.xy+offset/frame.size;
    return Vertex(vec4f(uv*vec2f(2.,-2.)+vec2f(-1.,1.),0.,1.),offset,index);
}

// Fold the local point into one sector and measure distance to its finite edge.
fn distance_to_shape(p:vec2f, radius:f32, sides:f32, rotation:f32)->f32{
    if sides<3. {return length(p)-radius;}
    let half_angle=3.14159265/sides;
    let theta=atan2(p.x,-p.y)-rotation;
    let angle=(fract(theta/(2.*half_angle))-.5)*2.*half_angle;
    let q=length(p)*vec2f(cos(angle),abs(sin(angle)));
    let edge=q.x-radius*cos(half_angle);
    let beyond=max(q.y-radius*sin(half_angle),0.);
    return select(edge,length(vec2f(edge,beyond)),beyond>0.);
}
// Solids: convex bodies inside a sphere of radius 1, seen from a short distance.
// x points right, y down and z towards the viewer. kind: 1 sphere, 2 cube, n prism, 100+n pyramid.
struct Hit { near:f32, far:f32, front:vec3f, back:vec3f }
fn face(kind:f32,i:i32)->vec4f {
    if kind<2.5 {
        var n=vec3f(0.);
        n[i/2]=select(-1.,1.,i%2==1);
        return vec4f(n,.57735);
    }
    if kind>100. {
        // Base at y .55 with corners .8 out, top at y -.95.
        let n=kind-100.;
        if i>=i32(n) {return vec4f(0.,1.,0.,.55);}
        let a=(f32(i)+.5)*6.28318530718/n;
        let inner=.8*cos(3.14159265/n);
        let l=length(vec2f(1.5,inner));
        return vec4f(sin(a)*1.5/l,-inner/l,cos(a)*1.5/l,.95*inner/l);
    }
    let sides=i32(kind);
    if i>=sides {return vec4f(0.,select(-1.,1.,i>sides),0.,.76);}
    let a=(f32(i)+.5)*6.28318530718/kind;
    return vec4f(sin(a),0.,cos(a),.65*cos(3.14159265/kind));
}
fn faces(kind:f32)->i32 {
    if kind>100. {return i32(kind)-99;}
    return select(i32(kind)+2,6,kind<2.5);}
fn trace(o:vec3f,d:vec3f,kind:f32)->Hit {
    var h=Hit(-1e5,1e5,vec3f(0.),vec3f(0.));
    if kind<1.5 {
        let b=dot(o,d);
        let q=b*b-dot(o,o)+1.;
        if q<0. {return Hit(1.,-1.,vec3f(0.),vec3f(0.));}
        let r=sqrt(q);
        return Hit(-b-r,-b+r,o+d*(-b-r),o+d*(-b+r));
    }
    for (var i=0;i<faces(kind);i++) {
        let f=face(kind,i);
        let slope=dot(f.xyz,d);
        let gap=f.w-dot(f.xyz,o);
        if abs(slope)<1e-6 {
            if gap<0. {return Hit(1.,-1.,vec3f(0.),vec3f(0.));}
            continue;
        }
        let t=gap/slope;
        if slope<0. { if t>h.near {h.near=t; h.front=f.xyz;} }
        else if t<h.far {h.far=t; h.back=f.xyz;}
    }
    return h;
}
// Normal with slightly rounded edges, and how close the nearest edge is.
fn rounded(p:vec3f,kind:f32,n:vec3f)->vec4f {
    if kind<1.5 {return vec4f(n,-1.);}
    var sum=vec3f(0.);
    var edge=-1.;
    for (var i=0;i<faces(kind);i++) {
        let f=face(kind,i);
        let d=dot(f.xyz,p)-f.w;
        let w=max(0.,1.+d/.055);
        sum+=f.xyz*w*w;
        if dot(f.xyz,n)<.999 {edge=max(edge,d);}
    }
    return vec4f(normalize(sum),edge);
}
// Body to view.
fn pose(s:BelShape)->mat3x3f {
    let c=cos(vec3f(s.geometry.w,-s.style.z,s.style.w));
    let k=sin(vec3f(s.geometry.w,-s.style.z,s.style.w));
    let z=mat3x3f(c.x,k.x,0.,-k.x,c.x,0.,0.,0.,1.);
    let x=mat3x3f(1.,0.,0.,0.,c.y,k.y,0.,-k.y,c.y);
    let y=mat3x3f(c.z,0.,-k.z,0.,1.,0.,k.z,0.,c.z);
    return z*x*y;
}
struct Ray { o:vec3f, d:vec3f }
fn eye(p:vec2f,kind:f32)->Ray {
    if kind<1.5 {return Ray(vec3f(p,4.),vec3f(0.,0.,-1.));}
    return Ray(vec3f(0.,0.,4.),normalize(vec3f(p,-4.)));
}
fn sub(i:i32)->vec2f {
    // Four points of a pixel, turned so that no two share a row or a column.
    let a=f32(i)*1.57079632679-1.8925469;
    return vec2f(cos(a),sin(a))*.3952847;
}
fn solid_ink(p:vec2f,pixel:f32,s:BelShape)->vec4f {
    let kind=-s.style.y;
    let view=pose(s);
    let body=transpose(view);
    var sum=vec4f(0.);
    for (var i=0;i<4;i++) {
        let ray=eye(p+sub(i)*pixel,kind);
        let o=body*ray.o;
        let d=body*ray.d;
        let h=trace(o,d,kind);
        if h.near>h.far {continue;}
        let r=rounded(o+d*h.near,kind,h.front);
        let n=view*r.xyz;
        let light=normalize(vec3f(-.45,-.75,.55));
        let diffuse=max(dot(n,light),0.);
        let bounce=.5+.5*n.y;
        let shine=pow(max(dot(n,normalize(light-ray.d)),0.),48.);
        let rim=pow(1.-max(dot(n,-ray.d),0.),3.);
        let lit=s.fill.rgb*(.16+.95*diffuse+.10*bounce)+vec3f(.45*shine)+(s.fill.rgb+.2)*.28*rim;
        var line=0.;
        if s.style.x>0. {
            let width=s.style.x*pixel;
            if kind<1.5 {line=f32(length(p)>1.-width);} else {line=f32(r.w>-width);}
        }
        let border=line*s.outline.a;
        let fill=s.fill.a*(1.-border);
        sum+=vec4f(lit*fill+s.outline.rgb*border,fill+border);
    }
    return vec4f(sum.rgb/max(sum.a,.00001),sum.a*.25);
}
// For materials: where the surface faces (+2 marks a solid) and where light seen
// through a solid glass body comes from, after bending and bouncing inside it.
// The second part is for grain: place along and across it in screen heights, then
// the way it runs.
struct Form { @location(0) light:vec4f, @location(1) skin:vec4f }
fn skin(p:vec3f,n:vec3f,kind:f32)->vec4f {
    if kind>1.5&&abs(n.y)>.7 {return vec4f(p.x,p.z+3.1,1.,0.);}
    if kind<1.5 {return vec4f(p.y,p.x+.06*sin(p.z*3.),0.,1.);}
    // Each side is cut from another part of the plank.
    return vec4f(p.y,dot(p,vec3f(n.z,0.,-n.x))+dot(n,vec3f(1.7,0.,2.9)),0.,1.);
}
@fragment fn form(v:Vertex)->Form {
    let s=frame.shapes[v.index];
    let radius=s.geometry.z*frame.size.y;
    let kind=-s.style.y;
    if kind<=0.||radius<=0. {discard;}
    let view=pose(s);
    let body=transpose(view);
    var sum=vec4f(0.);
    var hits=0.;
    var grain=vec4f(0.);
    for (var i=0;i<4;i++) {
        let ray=eye((v.offset+sub(i))/radius,kind);
        let o=body*ray.o;
        var d=body*ray.d;
        let h=trace(o,d,kind);
        if h.near>h.far {continue;}
        var p=o+d*h.near;
        let n=rounded(p,kind,h.front).xyz;
        let place=skin(p,h.front,kind);
        let along=view*vec3f(place.zw,0.);
        let facing=view*n;
        grain=vec4f(place.xy*s.geometry.z,(along-facing*dot(along,facing)).xy);
        d=refract(d,n,1./1.45);
        for (var bounce=0;bounce<4;bounce++) {
            let inside=trace(p,d,kind);
            p+=d*max(inside.far,0.);
            let m=rounded(p,kind,inside.back).xyz;
            let out=refract(d,-m,1.45);
            if dot(out,out)>.01 {d=out; break;}
            d=reflect(d,m);
        }
        sum+=vec4f((view*n).xy,(view*d).xy);
        hits+=1.;
    }
    if hits==0. {discard;}
    sum/=hits;
    return Form(vec4f(sum.xy+2.,sum.zw),grain);
}
fn ink(v:Vertex)->vec4f{
    let s=frame.shapes[v.index];
    let radius=s.geometry.z*frame.size.y;
    if radius<=0. {return vec4f(0.);}
    if s.style.y<0. {return solid_ink(v.offset/radius,1./radius,s);}
    let d=distance_to_shape(v.offset,radius,s.style.y,s.geometry.w);
    let w=max(0.,s.style.x)*.5;
    let outer=clamp(.5+w-d,0.,1.);
    let inner=clamp(.5-w-d,0.,1.);
    let border=(outer-inner)*s.outline.a;
    let fill=clamp(.5-d,0.,1.)*s.fill.a*(1.-border);
    let alpha=fill+border;
    return vec4f((fill*s.fill.rgb+border*s.outline.rgb)/max(alpha,.00001),alpha);
}
@fragment fn direct(v:Vertex)->@location(0) vec4f{
    return display_ink(v.pos.xy,ink(v));
}
struct Output { @location(0) display:vec4f,@location(1) history:vec4f }
@fragment fn feedback(v:Vertex)->Output{
    let c=ink(v);
    return Output(display_ink(v.pos.xy,c),c);
}
