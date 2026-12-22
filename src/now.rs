//! The time on the wall, in the place where the device is.

/// Seconds since midnight, the weekday (Sunday is 0) and the day of the month.
#[cfg(unix)]
pub fn local() -> [f32; 3] {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    let seconds = now.as_secs() as libc::time_t;
    let mut tm = std::mem::MaybeUninit::<libc::tm>::zeroed();
    // SAFETY: both pointers are valid for the call; all zeros is a valid `tm`.
    let tm = unsafe {
        libc::localtime_r(&seconds, tm.as_mut_ptr());
        tm.assume_init()
    };
    parts(
        [tm.tm_hour, tm.tm_min, tm.tm_sec],
        now.subsec_millis(),
        [tm.tm_wday, tm.tm_mday],
    )
}

#[cfg(windows)]
pub fn local() -> [f32; 3] {
    // SYSTEMTIME: year, month, weekday, day, hour, minute, second, milliseconds.
    #[link(name = "kernel32")]
    extern "system" {
        fn GetLocalTime(time: *mut [u16; 8]);
    }
    let mut t = [0u16; 8];
    // SAFETY: the array has the size and layout of SYSTEMTIME.
    unsafe { GetLocalTime(&mut t) };
    let t = t.map(i32::from);
    parts([t[4], t[5], t[6]], t[7] as u32, [t[2], t[3]])
}

#[cfg(target_arch = "wasm32")]
pub fn local() -> [f32; 3] {
    let t = js_sys::Date::new_0();
    let [h, m, s, day, date] =
        [t.get_hours(), t.get_minutes(), t.get_seconds(), t.get_day(), t.get_date()]
            .map(|v| v as i32);
    parts([h, m, s], t.get_milliseconds(), [day, date])
}

#[cfg(not(any(unix, windows, target_arch = "wasm32")))]
pub fn local() -> [f32; 3] {
    parts([0; 3], 0, [0, 1])
}

fn parts([h, m, s]: [i32; 3], millis: u32, [weekday, day]: [i32; 2]) -> [f32; 3] {
    let seconds = (h * 3600 + m * 60 + s.min(59)) as f32 + millis as f32 / 1000.;
    [seconds, weekday as f32, day as f32]
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_time_is_in_range() {
        assert_eq!(super::parts([10, 24, 36], 500, [1, 24]), [37476.5, 1., 24.]);
        let [seconds, weekday, day] = super::local();
        assert!((0. ..86400.).contains(&seconds));
        assert!((0. ..=6.).contains(&weekday) && (1. ..=31.).contains(&day));
    }
}
