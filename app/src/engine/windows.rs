use std::ffi::c_void;
use std::mem::size_of;
use std::ptr;

use langcaret_core::{render, CursorStyle, DetectedLanguage, Raster};
use windows::Win32::Foundation::{BOOL, HANDLE};
use windows::Win32::Graphics::Gdi::{
    CreateBitmap, CreateDIBSection, DeleteObject, GetDC, ReleaseDC, BITMAPINFO, BITMAPINFOHEADER,
    BI_RGB, DIB_RGB_COLORS, HGDIOBJ,
};
use windows::Win32::UI::Input::KeyboardAndMouse::GetKeyboardLayout;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateIconIndirect, GetForegroundWindow, GetWindowThreadProcessId, SetSystemCursor,
    SystemParametersInfoW, HCURSOR, HICON, ICONINFO, OCR_IBEAM, SPIF_SENDCHANGE, SPI_SETCURSORS,
};
use winreg::enums::{HKEY_CURRENT_USER, KEY_READ};
use winreg::types::FromRegValue;
use winreg::RegKey;

#[allow(dead_code)]
pub fn supported() -> bool {
    true
}

/// HKCU\Keyboard Layout\Preload holds one value per enabled input language,
/// numbered in Windows' own order (1 is the default at sign-in).
fn preload_values() -> Vec<String> {
    let Ok(key) = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey_with_flags(r"Keyboard Layout\Preload", KEY_READ)
    else {
        return Vec::new();
    };
    let mut entries: Vec<(u32, String)> = key
        .enum_values()
        .filter_map(|value| {
            let (name, data) = value.ok()?;
            let index = name.parse::<u32>().ok()?;
            let raw = String::from_reg_value(&data).ok()?;
            Some((index, raw))
        })
        .collect();
    entries.sort_by_key(|entry| entry.0);
    entries.into_iter().map(|(_, raw)| raw).collect()
}

pub fn enabled_languages() -> Result<Vec<DetectedLanguage>, String> {
    let values = preload_values();
    let languages = langcaret_core::detect_from_preload(&values);
    if languages.is_empty() {
        Err("Windows reported no keyboard layouts in HKCU\\Keyboard Layout\\Preload".to_string())
    } else {
        Ok(languages)
    }
}

/// The layout of the window the user is typing into, which is what Windows
/// itself switches on Win+Space.
pub fn active_language() -> Option<String> {
    unsafe {
        let foreground = GetForegroundWindow();
        if foreground.0.is_null() {
            return None;
        }
        let thread = GetWindowThreadProcessId(foreground, None);
        let layout = GetKeyboardLayout(thread);
        let langid = (layout.0 as usize as u32) & 0xFFFF;
        langcaret_core::describe_layout(&format!("{langid:08x}")).map(|language| language.tag)
    }
}

pub fn install(style: &CursorStyle) -> Result<(), String> {
    let raster = render(style);
    let hotspot = langcaret_core::raster::hotspot(style);
    unsafe {
        let cursor = build_cursor(&raster, hotspot)?;
        // SetSystemCursor takes ownership of the handle and destroys it.
        SetSystemCursor(HCURSOR(cursor.0), OCR_IBEAM)
            .map_err(|error| format!("SetSystemCursor failed: {error}"))?;
    }
    Ok(())
}

/// Asks Windows to reload the cursors from the registry, which undoes every
/// SetSystemCursor call this app made (and anyone else's).
pub fn restore_defaults() -> Result<(), String> {
    unsafe {
        SystemParametersInfoW(SPI_SETCURSORS, 0, None, SPIF_SENDCHANGE)
            .map_err(|error| format!("SystemParametersInfo(SPI_SETCURSORS) failed: {error}"))
    }
}

unsafe fn build_cursor(raster: &Raster, hotspot: (u32, u32)) -> Result<HICON, String> {
    let width = raster.width as i32;
    let height = raster.height as i32;

    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width,
            biHeight: -height, // negative: rows run top to bottom
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };

    let mut bits: *mut c_void = ptr::null_mut();
    let screen = GetDC(None);
    let colour = CreateDIBSection(
        screen,
        &info,
        DIB_RGB_COLORS,
        &mut bits,
        HANDLE::default(),
        0,
    )
    .map_err(|error| format!("CreateDIBSection failed: {error}"))?;
    ReleaseDC(None, screen);

    if bits.is_null() {
        let _ = DeleteObject(HGDIOBJ(colour.0));
        return Err("CreateDIBSection returned no pixel buffer".to_string());
    }
    // DIB pixels are 0xAARRGGBB stored little-endian, which is what the raster
    // already holds.
    let target = std::slice::from_raw_parts_mut(bits as *mut u32, raster.pixels.len());
    target.copy_from_slice(&raster.pixels);

    // 1-bit mask: 1 means "let the screen through", 0 means "draw the colour".
    let stride = (width as usize).div_ceil(16) * 2;
    let mut mask = vec![0u8; stride * height as usize];
    for y in 0..height as usize {
        for x in 0..width as usize {
            if raster.alpha(x as u32, y as u32) == 0 {
                mask[y * stride + x / 8] |= 1 << (7 - (x % 8));
            }
        }
    }
    let mask_bitmap = CreateBitmap(width, height, 1, 1, Some(mask.as_ptr() as *const c_void));

    let icon_info = ICONINFO {
        fIcon: BOOL(0),
        xHotspot: hotspot.0,
        yHotspot: hotspot.1,
        hbmMask: mask_bitmap,
        hbmColor: colour,
    };
    let cursor = CreateIconIndirect(&icon_info);

    let _ = DeleteObject(HGDIOBJ(mask_bitmap.0));
    let _ = DeleteObject(HGDIOBJ(colour.0));

    cursor.map_err(|error| format!("CreateIconIndirect failed: {error}"))
}
