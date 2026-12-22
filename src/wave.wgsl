// Each instance expands one PCM interval, one spectrum bar or one peak into a quad.
struct Style {
    options: vec4f, // bars, direction, channel, gradient
    end: vec4f,
    form: vec4f,    // corner, segments, gap, blended stops
    peak: vec4f,    // colour (negative: the bar's own), thickness (0: off)
    up: array<vec4f,8>,     // colour and start of vertical stops
    across: array<vec4f,8>,
}
struct Extra { bars:array<array<vec4f,64>,8>, peaks:array<array<vec4f,64>,8>, stereo:array<vec4f,1024>, style:array<Style,8> }
@group(0) @binding(1) var<uniform> extra:Extra;
fn sound(i:u32,channel:f32)->f32 {
    if channel<1. {return wave(i);}
    let n=min(i,2047u)+select(0u,2048u,channel>1.);
    return extra.stereo[n/4u][n%4u];
}
struct Stroke {
    @builtin(position) pos: vec4f,
    @location(0) local: vec2f,
    @location(1) dims: vec2f,
    @location(2) tint: vec4f,
    // Where level 0 is, pixels of level 1, wave, kind: 0 line, 1 bar, 2 peak, 3 filled shape.
    @location(3) @interpolate(flat) bar: vec4f,
}
fn point(w:Wave, i:u32, channel:f32)->vec2f {
    let center=w.shape.xy*frame.size;
    let amp=w.shape.z*frame.size.y;
    if w.tint.w == 1. {
        let angle=f32(i)*6.28318530718/2048.+w.style.z;
        let radius=max(0.,w.shape.w*frame.size.y+sound(i%2048u,channel)*amp);
        return center+radius*vec2f(sin(angle),-cos(angle));
    }
    return center+vec2f((f32(i)/2047.-.5)*w.style.x*frame.size.x,-sound(i,channel)*amp);
}
// Last stop at or before a place, or `base` before the first one.
fn stop_color(wave:u32, up:bool, at:f32, blended:bool, base:vec3f)->vec3f {
    var color=base; var start=0.;
    for (var k=0u;k<8u;k++) {
        var s=extra.style[wave].across[k];
        if up {s=extra.style[wave].up[k];}
        if s.w>1.5 {break;}
        if at<s.w {
            if blended {return mix(color,s.rgb,(at-start)/max(s.w-start,.0001));}
            return color;
        }
        color=s.rgb; start=s.w;
    }
    return color;
}
fn filled(level:f32, segments:f32)->f32 {
    if segments<1. {return level;}
    return ceil(clamp(level,0.,1.)*segments-.02)/segments;
}
fn measured(wave:u32,i:u32)->f32 { return extra.bars[wave][i/4u][i%4u]; }
fn held(wave:u32,i:u32)->f32 { return extra.peaks[wave][i/4u][i%4u]; }
fn place(p:vec2f)->vec4f { return vec4f(p/frame.size*vec2f(2.,-2.)+vec2f(-1.,1.),0.,1.); }
@vertex fn vertex(@builtin(vertex_index) v:u32,@builtin(instance_index) index:u32)->Stroke {
    let wave=index/2048u;
    let w=frame.waves[wave];
    let options=extra.style[wave].options;
    let form=extra.style[wave].form;
    let peak=extra.style[wave].peak;
    let count=max(options.x,1.);
    let bars=w.tint.w==2.||w.tint.w==4.;
    var i=index%2048u;
    var part=0u;
    if bars { part=i/u32(count); i=i%u32(count); }
    var a:vec2f;
    var b:vec2f;
    var radius=max(0.,w.style.y*.5);
    var opacity=clamp(w.style.w,0.,1.);
    var bar=vec4f(0.,1.,f32(wave),0.);
    let joined=extra.style[wave].end.w>1.5;
    if joined {
        // One filled shape: each piece goes from the middle of a bar to that of the next, and
        // nothing reaches past the first and the last bar, below 0 or above 1.
        let amp=w.shape.z*frame.size.y;
        let left=(w.shape.x-.5*w.style.x)*frame.size.x;
        let step=w.style.x*frame.size.x/max(count-1.,1.);
        let base=w.shape.y*frame.size.y;
        let next=min(i+1u,u32(count)-1u);
        let x=vec2f(left+f32(i)*step,left+f32(next)*step);
        if part==0u {
            let right=v==1u||v==4u||v==5u;
            let top=clamp(select(measured(wave,i),measured(wave,next),right),0.,1.)*amp;
            let up=select(0.,top+1.,v==2u||v==3u||v==5u);
            let at=vec2f(select(x.x,x.y,right),base-up);
            return Stroke(place(at),vec2f(up,top),vec2f(0.),vec4f(w.tint.xyz,opacity),vec4f(0.,amp,f32(wave),3.));
        }
        let line=max(.5,peak.w*.5);
        if part==2u||next==i {opacity=0.;}
        a=vec2f(x.x,base-min(clamp(held(wave,i),0.,1.)*amp+line,amp-line));
        b=vec2f(x.y,base-min(clamp(held(wave,next),0.,1.)*amp+line,amp-line));
        radius=line;
    } else if bars {
        let amp=w.shape.z*frame.size.y;
        var origin=w.shape.xy*frame.size;
        var dir=vec2f(0.,-1.);
        var room=1e6;
        if w.tint.w==2. {
            let step=w.style.x*frame.size.x/count;
            origin.x+=(f32(i)+.5-.5*count)*step;
            radius=min(radius,abs(step)*.46);
        } else {
            let angle=f32(i)*6.28318530718/count+w.style.z;
            dir=vec2f(sin(angle),-cos(angle));
            room=max(0.,w.shape.w)*frame.size.y;
            origin+=room*dir;
            radius=min(radius,max(.5,room*6.28318530718/count*.46));
        }
        if part==0u {
            let height=filled(extra.bars[wave][i/4u][i%4u],form.y)*amp;
            var below=0.; var above=height;
            if options.y==1. {above=0.; below=min(height,room);}
            if options.y==2. {below=min(height,room);}
            a=origin-dir*below;
            b=origin+dir*above;
            opacity*=clamp(abs(height),0.,1.);
            bar=vec4f(below,amp,f32(wave),1.);
        } else {
            var level=extra.peaks[wave][i/4u][i%4u];
            var side=1.;
            if options.y==1.||(options.y==2.&&part==2u) {side=-1.;}
            if part==2u&&options.y!=2. {opacity=0.;}
            var half_size=peak.w*.5;
            var middle=level*amp+half_size+1.;
            if form.y>=1. {
                let cell=amp/form.y;
                level=filled(level,form.y);
                middle=level*amp-.5*cell;
                half_size=.5*cell*(1.-form.z);
            }
            middle=min(middle,select(1e6,room,side<0.));
            opacity*=clamp(level*40.,0.,1.);
            let at=origin+dir*side*middle;
            a=at-dir*side*half_size;
            b=at+dir*side*half_size;
            bar=vec4f(middle,amp,f32(wave),2.);
        }
    } else {
        // A line through a few points of the sound instead of all.
        if extra.style[wave].end.w==1. {
            let center=w.shape.xy*frame.size;
            let size=vec2f(w.style.x*frame.size.x,-w.shape.z*frame.size.y);
            let n=max(count-1.,1.);
            a=center+size*vec2f(f32(i)/n-.5,measured(wave,i));
            b=center+size*vec2f(f32(i+1u)/n-.5,measured(wave,i+1u));
        } else if w.tint.w==0.&&options.x>1. {
            let step=2047./(options.x-1.);
            a=point(w,u32(f32(i)*step),options.z);
            b=point(w,u32(f32(i+1u)*step),options.z);
            i=u32(f32(i)*step);
        } else {
            a=point(w,i,options.z);
            b=point(w,i+1u,options.z);
        }
    }
    var tint=w.tint.xyz;
    let along=f32(i)/select(2047.,max(count-1.,1.),bars);
    if options.w>0. {
        // Circles come back to the first colour, without a seam.
        let t=select(along,1.-abs(2.*along-1.),w.tint.w==1.||w.tint.w==4.);
        tint=mix(tint,extra.style[wave].end.rgb,t);
    }
    tint=stop_color(wave,false,along,form.w>0.,tint);
    if joined&&peak.x>=0. {tint=peak.rgb;}
    let len=distance(a,b);
    let axis=select(vec2f(1.,0.),(b-a)/max(len,.0001),len>.0001);
    let normal=vec2f(-axis.y,axis.x);
    let pad=radius+1.;
    let local=vec2f(select(-pad,len+pad,v==1u||v==4u||v==5u),select(-pad,pad,v==2u||v==3u||v==5u));
    let pixel=a+axis*local.x+normal*local.y;
    let clip=pixel/frame.size*vec2f(2.,-2.)+vec2f(-1.,1.);
    return Stroke(vec4f(clip,0.,1.),local,vec2f(len,radius),vec4f(tint,opacity),bar);
}
// Distance to a rounded box; `corner` is 0 for square and 1 for fully round.
fn box(p:vec2f, half_size:vec2f, corner:f32)->f32 {
    let r=min(half_size.x,half_size.y)*clamp(corner,0.,1.);
    let q=abs(p)-half_size+r;
    return length(max(q,vec2f(0.)))+min(max(q.x,q.y),0.)-r;
}
fn ink(s:Stroke)->vec4f {
    if s.bar.w<.5 {
        let dist=length(vec2f(s.local.x-clamp(s.local.x,0.,s.dims.x),s.local.y));
        let alpha=clamp(s.dims.y+.5-dist,0.,1.)*min(1.,2.*s.dims.y);
        return vec4f(s.tint.rgb,s.tint.a*alpha);
    }
    let wave=u32(s.bar.z);
    let form=extra.style[wave].form;
    let peak=extra.style[wave].peak;
    if s.bar.w>2.5 {
        let color=stop_color(wave,true,s.local.x/max(abs(s.bar.y),.001),form.w>0.,s.tint.rgb);
        return vec4f(color,s.tint.a*clamp(s.local.y-s.local.x+.5,0.,1.));
    }
    var dist:f32;
    var level:f32;
    if s.bar.w>1.5 {
        // A peak is one small piece of the bar.
        dist=box(vec2f(s.local.x-.5*s.dims.x,s.local.y),vec2f(.5*s.dims.x,s.dims.y),form.x);
        level=s.bar.x/max(abs(s.bar.y),.001);
        if peak.x>=0. {
            return vec4f(peak.rgb,s.tint.a*clamp(.5-dist,0.,1.));
        }
    } else {
        let h=s.local.x-s.bar.x;
        let amp=max(abs(s.bar.y),.001);
        level=abs(h)/amp;
        if form.y>=1. {
            let cell=amp/form.y;
            let segment=floor(abs(h)/cell);
            let half_size=vec2f(.5*cell*(1.-form.z),s.dims.y);
            dist=box(vec2f(abs(h)-(segment+.5)*cell,s.local.y),half_size,form.x);
            // Only whole segments inside the bar.
            let end=select(s.bar.x,s.dims.x-s.bar.x,h>0.);
            if (segment+.5)*cell>end {return vec4f(0.);}
            level=(segment+.5)/form.y;
        } else {
            // Round ends reach past the bar, square ones do not.
            let more=s.dims.y*clamp(form.x,0.,1.);
            dist=box(vec2f(s.local.x-.5*s.dims.x,s.local.y),vec2f(.5*s.dims.x+more,s.dims.y),form.x);
        }
    }
    let color=stop_color(wave,true,level,form.w>0.,s.tint.rgb);
    return vec4f(color,s.tint.a*clamp(.5-dist,0.,1.)*min(1.,2.*s.dims.y));
}
@fragment fn direct(s:Stroke)->@location(0) vec4f {
    return display_ink(s.pos.xy,ink(s));
}
struct WaveOutput { @location(0) display:vec4f, @location(1) history:vec4f }
@fragment fn feedback(s:Stroke)->WaveOutput {
    let c=ink(s);
    return WaveOutput(display_ink(s.pos.xy,c),c);
}
