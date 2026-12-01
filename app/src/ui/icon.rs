use std::ffi::c_void;
use std::mem::size_of;
use std::ptr;

use langcaret_core::{render, CursorStyle, HaloRadius, Raster};
use windows::Win32::Foundation::{BOOL, HANDLE};
use windows::Win32::Graphics::Gdi::{
    CreateBitmap, CreateDIBSection, DeleteObject, GetDC, ReleaseDC, BITMAPINFO, BITMAPINFOHEADER,
    BI_RGB, DIB_RGB_COLORS, HGDIOBJ,
};
use windows::Win32::UI::WindowsAndMessaging::{CreateIconIndirect, HICON, ICONINFO};

/// Orange halo with a white text caret (with caps) centred inside it.
pub unsafe fn app_icon() -> HICON {
    let style = CursorStyle::new(HaloRadius::Large, "#F97316");
    let mut raster = render(&style);
    draw_caret_overlay(&mut raster);
    icon_from(&raster).unwrap_or_default()
}

fn draw_caret_overlay(raster: &mut Raster) {
    let w = raster.width;
    let h = raster.height;
    let cx = w / 2;
    let top = 6;
    let bottom = h - 6;
    let cap_half = 5;
    let caret_colour: u32 = 0xFFFF_FFFF;

    let mut set = |x: u32, y: u32| {
        if x < w && y < h {
            raster.pixels[(y * w + x) as usize] = caret_colour;
        }
    };

    // Vertical stick (2 px wide)
    for y in top..bottom {
        set(cx - 1, y);
        set(cx, y);
    }

    // Top and bottom caps (2 px tall)
    for x in (cx - cap_half)..(cx + cap_half) {
        set(x, top);
        set(x, top + 1);
        set(x, bottom - 2);
        set(x, bottom - 1);
    }
}

unsafe fn icon_from(raster: &Raster) -> Result<HICON, String> {
    let width = raster.width as i32;
    let height = raster.height as i32;

    let header = BITMAPINFO {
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
        &header,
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
    let target = std::slice::from_raw_parts_mut(bits as *mut u32, raster.pixels.len());
    target.copy_from_slice(&raster.pixels);

    // 1-bit mask: 1 is transparent, 0 draws the colour pixel.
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

    let info = ICONINFO {
        fIcon: BOOL(1),
        xHotspot: 0,
        yHotspot: 0,
        hbmMask: mask_bitmap,
        hbmColor: colour,
    };
    let icon = CreateIconIndirect(&info);

    let _ = DeleteObject(HGDIOBJ(mask_bitmap.0));
    let _ = DeleteObject(HGDIOBJ(colour.0));

    icon.map_err(|error| format!("CreateIconIndirect failed: {error}"))
}
