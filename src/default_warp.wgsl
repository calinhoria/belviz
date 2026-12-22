fn belviz_coord(uv:vec2f)->vec2f {
    let aspect = frame.size / frame.size.y;
    let p = (uv - 0.5) * aspect;
    let dt = frame.motion.x;
    let drive = 1.0 + frame.response * frame.bass;
    // Inverse mapping from the destination to the previous frame.
    let angle = -frame.motion.z * dt * drive;
    let c = cos(angle);
    let s = sin(angle);
    let rotated = vec2f(c*p.x-s*p.y, s*p.x+c*p.y);
    let phase = frame.time * 1.7;
    let flow = sin(12.0*p.yx + vec2f(phase,-phase)) * min(length(p)*3.0, 1.0);
    let source = rotated * exp(-frame.motion.y * dt * drive)
                 + flow * frame.motion.w * dt * drive;
    return source / aspect + 0.5;
}

