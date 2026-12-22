@group(0) @binding(1) var history: texture_2d<f32>;
@group(0) @binding(2) var linear_sampler: sampler;

struct Output {
    @location(0) display: vec4f,
    @location(1) next_frame: vec4f,
}

@fragment fn fs(@builtin(position) pixel: vec4f) -> Output {
    let uv = pixel.xy / frame.size;
    let coord = belviz_coord(uv);
    let inside = all(coord >= vec2f(0.0)) && all(coord <= vec2f(1.0));
    let old = textureSampleLevel(history, linear_sampler, coord, 0.0).rgb;
    let trail = select(vec3f(0.0), old * frame.retention, inside);
    let result = vec4f(max(visualize(uv), trail), 1.0);
    return Output(result, result);
}
