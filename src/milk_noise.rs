// Periodic Catmull-Rom interpolation, one axis at a time.
pub fn generate(
    grid: usize,
    side: usize,
    volume: bool,
    mut seed: crate::milk_seed::Stream,
) -> Vec<u8> {
    let mut dims = [grid, grid, if volume { grid } else { 1 }];
    let mut data: Vec<f32> = (0..4 * dims.iter().product::<usize>())
        .map(|_| (seed.next() >> 24) as f32)
        .collect();
    if grid != side {
        for axis in 0..if volume { 3 } else { 2 } {
            let stride = 4 * dims[..axis].iter().product::<usize>();
            let mut out = Vec::with_capacity(data.len() * side / grid);
            for row in data.chunks_exact(stride * grid) {
                for x in 0..side {
                    let u = x as f32 * grid as f32 / side as f32;
                    let k = u as usize;
                    let t = u.fract();
                    for i in 0..stride {
                        let [a, b, c, d] =
                            [k + grid - 1, k, k + 1, k + 2].map(|j| row[(j % grid) * stride + i]);
                        out.push(
                            b + 0.5
                                * t
                                * (c - a
                                    + t * (2. * a - 5. * b + 4. * c - d
                                        + t * (3. * (b - c) + d - a))),
                        );
                    }
                }
            }
            data = out;
            dims[axis] = side;
        }
    }
    data.into_iter().map(|v| v.round() as u8).collect()
}

#[test]
fn shared_bytes() {
    let bytes = |seed| {
        generate(
            4,
            16,
            true,
            crate::milk_seed::Stream::new(seed, "noisevol_lq"),
        )
    };
    assert_eq!(bytes(1), bytes(1));
    assert_ne!(bytes(1), bytes(2));
    assert_eq!(bytes(1).len(), 4 * 16 * 16 * 16);
}
