struct MeshPoint { @builtin(position) pos:vec4f, @location(0) coord:vec2f }
@vertex fn mesh(@location(0) point:vec4f,@location(1) initial:vec4f)->MeshPoint {
    let p=point.xy*.5+.5;
    return MeshPoint(vec4f(point.x,-point.y,0.,1.),belviz_vertex(point,initial));
}
