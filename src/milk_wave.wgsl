struct Vertex { @builtin(position) pos: vec4f, @location(0) color: vec4f }
@vertex fn vertex(@location(0) xy:vec2f, @location(1) ink:vec4f, @builtin(instance_index) i:u32)->Vertex {
    let offset=vec2f(f32(i&1u),f32(i>>1u))*2./frame.size;
    return Vertex(vec4f(xy+offset,0.,1.),ink);
}
struct Pair { @location(0) display:vec4f, @location(1) history:vec4f }
@fragment fn feedback(v:Vertex)->Pair {
    return Pair(display_ink(v.pos.xy,v.color),v.color);
}
@fragment fn direct(v:Vertex)->@location(0) vec4f {
    return display_ink(v.pos.xy,v.color);
}
