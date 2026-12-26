//! Asks for `galaga.zip` when the game starts without one.
use galaga_voxel::rom::Roms;

/// Keeps asking until a good zip is chosen, or returns None if the player
/// gives up. The zip is copied beside the program, so it only asks once.
#[cfg(windows)]
pub fn for_zip(why: Option<String>) -> Option<Roms> {
    use galaga_voxel::rom::{home, ZIP};
    let mut why = why.unwrap_or_else(|| {
        "Galaga needs your own galaga.zip: the MAME set, Namco rev. B. You only need to choose it once.".into()
    });
    loop {
        if !windows::choose(&why) {
            return None;
        }
        let Some(zip) = windows::pick_zip() else { continue };
        match Roms::read(&zip) {
            Ok(roms) => {
                let folder = home().join("roms");
                let kept = std::fs::create_dir_all(&folder).and_then(|()| std::fs::copy(&zip, folder.join(ZIP)));
                if let Err(e) = kept {
                    eprintln!("galaga: could not keep a copy of the zip: {e}");
                }
                return Some(roms);
            }
            Err(e) => why = e,
        }
    }
}

#[cfg(not(windows))]
pub fn for_zip(why: Option<String>) -> Option<Roms> {
    eprintln!("galaga: {}", why.unwrap_or_else(|| "put your galaga.zip (MAME, Namco rev. B) beside the game or, on Batocera, in roms/mame".into()));
    None
}

#[cfg(windows)]
mod windows {
    use std::os::windows::ffi::OsStringExt;
    use std::path::PathBuf;
    use std::ptr::null_mut;
    use windows_sys::Win32::UI::Controls::Dialogs::{
        GetOpenFileNameW, OFN_FILEMUSTEXIST, OFN_HIDEREADONLY, OFN_NOCHANGEDIR, OPENFILENAMEW,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, IDOK, MB_ICONINFORMATION, MB_OKCANCEL};

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain([0]).collect()
    }

    /// Says what is needed; false to give up.
    pub fn choose(why: &str) -> bool {
        let text = wide(&format!("{why}\n\nPress OK to choose the file."));
        // SAFETY: both texts end in 0 and outlive the call.
        unsafe { MessageBoxW(null_mut(), text.as_ptr(), wide("Galaga").as_ptr(), MB_OKCANCEL | MB_ICONINFORMATION) == IDOK }
    }

    pub fn pick_zip() -> Option<PathBuf> {
        let (title, filter) = (wide("Choose galaga.zip"), wide("Zip files\0*.zip\0"));
        let mut file = vec![0u16; 32768];
        // SAFETY: the buffers outlive the call and `nMaxFile` is the real size.
        let chosen = unsafe {
            let mut open: OPENFILENAMEW = std::mem::zeroed();
            open.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
            open.lpstrFilter = filter.as_ptr();
            open.lpstrFile = file.as_mut_ptr();
            open.nMaxFile = file.len() as u32;
            open.lpstrTitle = title.as_ptr();
            open.Flags = OFN_FILEMUSTEXIST | OFN_HIDEREADONLY | OFN_NOCHANGEDIR;
            GetOpenFileNameW(&mut open) != 0
        };
        let end = file.iter().position(|c| *c == 0)?;
        chosen.then(|| std::ffi::OsString::from_wide(&file[..end]).into())
    }
}
