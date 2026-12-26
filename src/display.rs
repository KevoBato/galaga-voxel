//! Fits the arcade picture to the window, and the window to the screen.
use crate::game::{H, W};

/// Where one output pixel samples: two source pixels and the blend toward the second
/// (0..=256). `None` is outside the picture.
type Sample = Option<(usize, usize, u32)>;

fn axis(output: usize, source: usize, scale: f64) -> Vec<Sample> {
    (0..output)
        .map(|i| {
            let position = (i as f64 + 0.5 - output as f64 / 2.0) / scale + source as f64 / 2.0;
            if position < 0.0 || position >= source as f64 {
                return None;
            }
            // Blend only the output pixels that straddle two source pixels. Whole-number
            // scales never straddle, so they stay exact.
            let texel = position - 0.5;
            let blend = ((texel - texel.floor() - 0.5) * scale + 0.5).clamp(0.0, 1.0);
            let clamp = |v: f64| v.clamp(0.0, source as f64 - 1.0) as usize;
            Some((clamp(texel.floor()), clamp(texel.floor() + 1.0), (blend * 256.0).round() as u32))
        })
        .collect()
}

fn blend(a: u32, b: u32, weight: u32) -> u32 {
    if weight == 0 || a == b {
        return a;
    }
    let mix = |shift: u32| {
        let channel = |c: u32| (c >> shift) & 0xFF;
        ((channel(a) * (256 - weight) + channel(b) * weight) >> 8) << shift
    };
    mix(16) | mix(8) | mix(0)
}

fn scale_for(width: usize, height: usize) -> f64 {
    (width as f64 / W as f64).min(height as f64 / H as f64)
}

/// Scales the picture to a window, in the middle with its shape kept.
#[derive(Default)]
pub struct Scaler {
    size: (usize, usize),
    columns: Vec<Sample>,
    rows: Vec<Sample>,
    stretched: Vec<u32>,
    out: Vec<u32>,
}

impl Scaler {
    /// Returns a `width` by `height` picture that can be drawn on further.
    pub fn fit(&mut self, picture: &[u32], width: usize, height: usize) -> &mut [u32] {
        if self.size != (width, height) {
            let scale = scale_for(width, height);
            *self = Self {
                size: (width, height),
                columns: axis(width, W, scale),
                rows: axis(height, H, scale),
                stretched: vec![0; width * H],
                out: vec![0; width * height],
            };
        }
        for (source, line) in picture.as_chunks::<W>().0.iter().zip(self.stretched.chunks_exact_mut(width)) {
            for (pixel, sample) in line.iter_mut().zip(&self.columns) {
                *pixel = sample.map_or(0, |(a, b, weight)| blend(source[a], source[b], weight));
            }
        }
        for (line, sample) in self.out.chunks_exact_mut(width).zip(&self.rows) {
            let row = |r: usize| &self.stretched[r * width..(r + 1) * width];
            match *sample {
                None => line.fill(0),
                Some((a, _, 0)) => line.copy_from_slice(row(a)),
                Some((a, b, weight)) => {
                    for ((pixel, &above), &below) in line.iter_mut().zip(row(a)).zip(row(b)) {
                        *pixel = blend(above, below, weight);
                    }
                }
            }
        }
        &mut self.out
    }
}

/// Primary monitor size in physical pixels. Call before creating any window: it also
/// stops Windows from rescaling this process on displays set above 100%.
#[cfg(windows)]
pub fn monitor_size() -> (usize, usize) {
    use windows_sys::Win32::UI::HiDpi::{SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN};
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        (GetSystemMetrics(SM_CXSCREEN).max(224) as usize, GetSystemMetrics(SM_CYSCREEN).max(288) as usize)
    }
}

#[cfg(target_os = "linux")]
pub fn monitor_size() -> (usize, usize) {
    let [_, _, w, h] = crate::linux::monitor().unwrap_or([0, 0, 1920, 1080]);
    (w as usize, h as usize)
}

#[cfg(not(any(windows, target_os = "linux")))]
pub fn monitor_size() -> (usize, usize) {
    (1920, 1080)
}

/// A window's look and place before it filled the screen.
#[derive(Clone, Copy, Debug)]
#[cfg_attr(not(windows), allow(dead_code))]
pub struct Windowed {
    style: isize,
    rect: [i32; 4],
}

/// Makes the window fill its monitor, or puts it back in a frame where it
/// was before (`saved`), or in the middle if it never had one.
#[cfg(windows)]
pub fn set_fullscreen(window: *mut std::ffi::c_void, on: bool, saved: &mut Option<Windowed>) {
    use windows_sys::Win32::Foundation::RECT;
    use windows_sys::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetWindowLongPtrW, GetWindowRect, SetWindowLongPtrW, SetWindowPos, GWL_STYLE, SWP_FRAMECHANGED, SWP_NOZORDER,
        SWP_SHOWWINDOW, WS_OVERLAPPEDWINDOW, WS_POPUP, WS_VISIBLE,
    };
    if window.is_null() {
        return;
    }
    // SAFETY: `window` is this program's own open window, on this thread.
    unsafe {
        let mut info: MONITORINFO = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST), &mut info) == 0 {
            return;
        }
        let m = info.rcMonitor;
        let screen = [m.left, m.top, m.right, m.bottom];
        let (style, [x0, y0, x1, y1]) = if on {
            let mut r: RECT = std::mem::zeroed();
            GetWindowRect(window, &mut r);
            let rect = [r.left, r.top, r.right, r.bottom];
            *saved = Some(Windowed { style: GetWindowLongPtrW(window, GWL_STYLE), rect });
            ((WS_POPUP | WS_VISIBLE) as isize, screen)
        } else {
            let (w, h) = ((screen[2] - screen[0]) * 2 / 3, (screen[3] - screen[1]) * 2 / 3);
            let (x, y) = (screen[0] + w / 4, screen[1] + h / 4);
            let middle = Windowed { style: (WS_OVERLAPPEDWINDOW | WS_VISIBLE) as isize, rect: [x, y, x + w, y + h] };
            let back = saved.take().unwrap_or(middle);
            (back.style, back.rect)
        };
        SetWindowLongPtrW(window, GWL_STYLE, style);
        let flags = SWP_NOZORDER | SWP_FRAMECHANGED | SWP_SHOWWINDOW;
        SetWindowPos(window, std::ptr::null_mut(), x0, y0, x1 - x0, y1 - y0, flags);
    }
}

#[cfg(target_os = "linux")]
pub fn set_fullscreen(window: *mut std::ffi::c_void, on: bool, saved: &mut Option<Windowed>) {
    let mut place = saved.take().map(|w| w.rect);
    crate::linux::set_fullscreen(window as std::ffi::c_ulong, on, &mut place);
    *saved = place.map(|rect| Windowed { style: 0, rect });
}

#[cfg(not(any(windows, target_os = "linux")))]
pub fn set_fullscreen(_: *mut std::ffi::c_void, _: bool, _: &mut Option<Windowed>) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whole_number_scales_are_exact_and_centered() {
        let picture: Vec<u32> = (0..W * H).map(|i| i as u32).collect();
        let mut s = Scaler::default();
        let out = s.fit(&picture, W * 3 + 10, H * 3);
        for (x, y) in [(0, 0), (W - 1, 0), (100, 200), (W - 1, H - 1)] {
            for (dx, dy) in [(0, 0), (2, 2)] {
                assert_eq!(out[(y * 3 + dy) * (W * 3 + 10) + 5 + x * 3 + dx], (y * W + x) as u32);
            }
        }
        assert_eq!((out[4], out[5 + W * 3]), (0, 0));
    }

    #[test]
    fn any_window_size_works() {
        let mut s = Scaler::default();
        for (w, h) in [(1, 1), (1920, 1080), (333, 7), (7, 333)] {
            assert_eq!(s.fit(&[7; W * H], w, h).len(), w * h);
        }
    }
}
