//! What the iPhone app (`ios/main.m`) and the Android app (`android/bridge.c`)
//! call. `ios/galaga.h` declares the same. Only one call may run at a time,
//! except `gv_sound`.
use std::ffi::{c_char, CStr};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use crate::audio::Queue;
use crate::gallery;
use crate::gpu::Gpu;
use crate::mobile::{Input, Phone};
use crate::pad::{PadKind, PadState};
use crate::rom::{self, Roms};

pub struct App {
    phone: Phone,
    gpu: Option<Gpu>,
}

#[repr(C)]
pub struct GvInput {
    buttons: u32,
    /// 0 for touch, then `PadKind` in order.
    pad: u32,
    left: [f32; 2],
    tapped: u32,
    tap: [i32; 2],
    margin: u32,
}

/// Copies `text` into `out`, cut to fit and ended with a nul.
unsafe fn tell(text: &str, out: *mut c_char, size: usize) {
    if size == 0 {
        return;
    }
    let mut n = text.len().min(size - 1);
    while !text.is_char_boundary(n) {
        n -= 1;
    }
    std::ptr::copy_nonoverlapping(text.as_ptr(), out.cast(), n);
    *out.add(n) = 0;
}

unsafe fn path(text: *const c_char) -> PathBuf {
    PathBuf::from(CStr::from_ptr(text).to_string_lossy().into_owned())
}

/// Starts the game with the `galaga.zip` in `folder`, the app's own
/// documents, or in the app. Null, with the reason in `error`, without one.
///
/// # Safety
/// `folder` must be a C string and `error` hold `size` bytes. Only one game
/// may be open.
#[no_mangle]
pub unsafe extern "C" fn gv_open(folder: *const c_char, error: *mut c_char, size: usize) -> *mut App {
    let folder = path(folder);
    let log = folder.join("crash.txt");
    std::panic::set_hook(Box::new(move |why| {
        eprintln!("{why}");
        let _ = std::fs::write(&log, why.to_string());
    }));
    // `rom::find` looks in the current folder first, then inside the app.
    let _ = std::env::set_current_dir(&folder);
    match rom::find() {
        Ok(roms) => Box::into_raw(Box::new(App { phone: Phone::new(&roms, &folder), gpu: None })),
        Err(why) => {
            tell(&why.unwrap_or_default(), error, size);
            std::ptr::null_mut()
        }
    }
}

/// Checks the zip file at `zip` and keeps a copy for `gv_open` to find.
///
/// # Safety
/// As for `gv_open`; `zip` must be a C string.
#[no_mangle]
pub unsafe extern "C" fn gv_install_zip(
    zip: *const c_char, folder: *const c_char, error: *mut c_char, size: usize,
) -> bool {
    let done = std::fs::read(path(zip)).map_err(|e| format!("Could not read the file: {e}")).and_then(|bytes| {
        Roms::from_zip(&bytes)?;
        std::fs::write(path(folder).join(rom::ZIP), &bytes).map_err(|e| format!("Could not keep the file: {e}"))
    });
    done.inspect_err(|e| tell(e, error, size)).is_ok()
}

/// Runs and draws one frame. Returns 1 while a game is on, plus 2 while the
/// menu is open, or -1 with a reason in `error` if drawing can't start.
///
/// # Safety
/// `app` must come from `gv_open`, and an OpenGL ES 3.0 context must be
/// current, the same one every time, with its screen bound.
#[no_mangle]
pub unsafe extern "C" fn gv_frame(
    app: *mut App, input: *const GvInput, dt: f32, w: u32, h: u32, error: *mut c_char, size: usize,
) -> i32 {
    let (app, i) = (&mut *app, &*input);
    let gpu = match &mut app.gpu {
        Some(gpu) => {
            gpu.aim();
            gpu
        }
        empty => match Gpu::current() {
            Ok(gpu) => empty.insert(gpu),
            Err(e) => {
                tell(&e, error, size);
                return -1;
            }
        },
    };
    let kind = match i.pad {
        1 => Some(PadKind::Xbox),
        2 => Some(PadKind::PlayStation),
        3 => Some(PadKind::Nintendo),
        4 => Some(PadKind::Other),
        _ => None,
    };
    let input = Input {
        pad: PadState { kind, buttons: i.buttons, left: i.left.into(), ..PadState::default() },
        tap: (i.tapped != 0).then_some(i.tap.into()),
        margin: i.margin as usize,
    };
    app.phone.update(&input, dt, (w as usize, h as usize));
    app.phone.draw(gpu);
    i32::from(app.phone.playing()) | i32::from(app.phone.menu_open()) << 1
}

/// Call when the system took the OpenGL context away, before drawing in a new one.
///
/// # Safety
/// `app` must come from `gv_open`.
#[no_mangle]
pub unsafe extern "C" fn gv_lost(app: *mut App) {
    (*app).gpu = None;
    (*app).phone.redraw();
}

/// Call when the app leaves the screen.
///
/// # Safety
/// `app` must come from `gv_open`.
#[no_mangle]
pub unsafe extern "C" fn gv_pause(app: *mut App) {
    (*app).phone.pause();
}

/// The game's sound, for `gv_sound`. Ask for it once.
///
/// # Safety
/// `app` must come from `gv_open`.
#[no_mangle]
pub unsafe extern "C" fn gv_queue(app: *mut App) -> *const Mutex<Queue> {
    Arc::into_raw((*app).phone.audio().queue())
}

/// Writes the next `count` samples, mono at 48000 Hz. For the audio thread.
///
/// # Safety
/// `queue` must come from `gv_queue`; `out` must hold `count` samples.
#[no_mangle]
pub unsafe extern "C" fn gv_sound(queue: *const Mutex<Queue>, out: *mut f32, count: u32) {
    let out = std::slice::from_raw_parts_mut(out, count as usize);
    let mut some = [0i16; 512];
    for part in out.chunks_mut(some.len()) {
        let samples = &mut some[..part.len()];
        match (*queue).lock() {
            Ok(mut q) => q.fill(samples),
            Err(_) => samples.fill(0),
        }
        for (o, s) in part.iter_mut().zip(samples) {
            *o = f32::from(*s) / 32768.0;
        }
    }
}

/// Draws the models in made-up colours without ROMs, to check drawing in the
/// simulator.
///
/// # Safety
/// As for `gv_frame`.
#[no_mangle]
pub unsafe extern "C" fn gv_draw_test(w: u32, h: u32, error: *mut c_char, size: usize) -> bool {
    match Gpu::current() {
        Ok(mut gpu) => {
            let sides = [(0, 0.0, 0.0), (3, 0.7, 0.8)];
            let colours = |_, colour: u8| if colour % 2 == 0 { [0x2090D0, 0xF06020, 0xF0E040] } else { [0xE8E8F0, 0xE02020, 0x3060FF] };
            gpu.draw_scene(&gallery::frame((w as usize, h as usize), 4, &sides, colours));
            gpu.present();
            true
        }
        Err(e) => {
            tell(&e, error, size);
            false
        }
    }
}
