//! Crisp antialiased UI text rasterizer with native Windows Japanese/English
//! font support (Yu Gothic UI / Segoe UI) and a clean cross-platform fallback.

pub struct TextRasterizer {
    #[cfg(windows)]
    gdi: GdiRasterizer,
}

impl TextRasterizer {
    pub fn new() -> Self {
        Self {
            #[cfg(windows)]
            gdi: GdiRasterizer::new(),
        }
    }

    /// Draw `text` left-aligned inside `[x, y, max_w, h]` onto an RGBA8 canvas.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        canvas: &mut [u8],
        canvas_w: u32,
        canvas_h: u32,
        x: i32,
        y: i32,
        max_w: i32,
        h: i32,
        text: &str,
        size_px: i32,
        bold: bool,
        color: [u8; 4],
        center_x: bool,
    ) {
        if text.is_empty() || max_w <= 2 || h <= 2 || color[3] == 0 {
            return;
        }
        #[cfg(windows)]
        {
            self.gdi.draw(
                canvas, canvas_w, canvas_h, x, y, max_w, h, text, size_px, bold, color, center_x,
            );
        }
        #[cfg(not(windows))]
        {
            let _ = bold;
            fallback_draw(
                canvas, canvas_w, canvas_h, x, y, max_w, h, text, size_px, color, center_x,
            );
        }
    }
}

#[cfg(windows)]
mod win_gdi {
    use std::collections::HashMap;
    use std::ffi::c_void;

    type Hdc = *mut c_void;
    type Hbitmap = *mut c_void;
    type Hfont = *mut c_void;
    type Hgdiobj = *mut c_void;

    #[repr(C)]
    struct BitmapInfoHeader {
        bi_size: u32,
        bi_width: i32,
        bi_height: i32,
        bi_planes: u16,
        bi_bit_count: u16,
        bi_compression: u32,
        bi_size_image: u32,
        bi_x_pels_per_meter: i32,
        bi_y_pels_per_meter: i32,
        bi_clr_used: u32,
        bi_clr_important: u32,
    }

    #[repr(C)]
    struct BitmapInfo {
        bmi_header: BitmapInfoHeader,
        bmi_colors: [u32; 1],
    }

    #[repr(C)]
    struct Rect {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }

    #[link(name = "gdi32")]
    extern "system" {
        fn CreateCompatibleDC(hdc: Hdc) -> Hdc;
        fn DeleteDC(hdc: Hdc) -> i32;
        fn CreateDIBSection(
            hdc: Hdc,
            pbmi: *const BitmapInfo,
            usage: u32,
            ppv_bits: *mut *mut c_void,
            h_section: *mut c_void,
            offset: u32,
        ) -> Hbitmap;
        fn SelectObject(hdc: Hdc, h: Hgdiobj) -> Hgdiobj;
        fn DeleteObject(ho: Hgdiobj) -> i32;
        fn CreateFontW(
            c_height: i32,
            c_width: i32,
            c_escapement: i32,
            c_orientation: i32,
            c_weight: i32,
            b_italic: u32,
            b_underline: u32,
            b_strike_out: u32,
            i_char_set: u32,
            i_out_precision: u32,
            i_clip_precision: u32,
            i_quality: u32,
            i_pitch_and_family: u32,
            psz_face_name: *const u16,
        ) -> Hfont;
        fn SetBkMode(hdc: Hdc, mode: i32) -> i32;
        fn SetTextColor(hdc: Hdc, color: u32) -> u32;
        fn GdiFlush() -> i32;
    }

    #[link(name = "user32")]
    extern "system" {
        fn DrawTextW(
            hdc: Hdc,
            lpch_text: *const u16,
            cch_text: i32,
            lprc: *mut Rect,
            format: u32,
        ) -> i32;
    }

    const TRANSPARENT: i32 = 1;
    const ANTIALIASED_QUALITY: u32 = 4;
    const DEFAULT_CHARSET: u32 = 1;
    const DT_LEFT: u32 = 0x0000;
    const DT_CENTER: u32 = 0x0001;
    const DT_VCENTER: u32 = 0x0004;
    const DT_SINGLELINE: u32 = 0x0020;
    const DT_NOPREFIX: u32 = 0x0800;
    const DT_END_ELLIPSIS: u32 = 0x8000;

    pub struct GdiRasterizer {
        hdc: Hdc,
        hbmp: Hbitmap,
        old_bmp: Hgdiobj,
        bits: *mut u8,
        w: i32,
        h: i32,
        fonts: HashMap<(i32, bool), Hfont>,
    }

    impl GdiRasterizer {
        pub fn new() -> Self {
            let mut r = Self {
                hdc: std::ptr::null_mut(),
                hbmp: std::ptr::null_mut(),
                old_bmp: std::ptr::null_mut(),
                bits: std::ptr::null_mut(),
                w: 0,
                h: 0,
                fonts: HashMap::new(),
            };
            // SAFETY: Creates a memory DC owned exclusively by this struct.
            unsafe {
                r.hdc = CreateCompatibleDC(std::ptr::null_mut());
                if !r.hdc.is_null() {
                    SetBkMode(r.hdc, TRANSPARENT);
                    SetTextColor(r.hdc, 0x00FF_FFFF);
                }
            }
            r.ensure_surface(512, 48);
            r
        }

        fn ensure_surface(&mut self, w: i32, h: i32) -> bool {
            if self.hdc.is_null() {
                return false;
            }
            let need_w = w.max(64).min(2048);
            let need_h = h.max(24).min(256);
            if need_w <= self.w && need_h <= self.h && !self.bits.is_null() {
                return true;
            }
            let next_w = need_w.max(self.w);
            let next_h = need_h.max(self.h);
            // SAFETY: Releases old DIB before allocating a new top-down 32bpp DIB.
            unsafe {
                if !self.hbmp.is_null() {
                    SelectObject(self.hdc, self.old_bmp);
                    DeleteObject(self.hbmp);
                    self.hbmp = std::ptr::null_mut();
                    self.bits = std::ptr::null_mut();
                }
                let bmi = BitmapInfo {
                    bmi_header: BitmapInfoHeader {
                        bi_size: std::mem::size_of::<BitmapInfoHeader>() as u32,
                        bi_width: next_w,
                        bi_height: -next_h,
                        bi_planes: 1,
                        bi_bit_count: 32,
                        bi_compression: 0,
                        bi_size_image: 0,
                        bi_x_pels_per_meter: 0,
                        bi_y_pels_per_meter: 0,
                        bi_clr_used: 0,
                        bi_clr_important: 0,
                    },
                    bmi_colors: [0],
                };
                let mut ptr: *mut c_void = std::ptr::null_mut();
                let bmp = CreateDIBSection(
                    self.hdc,
                    &bmi,
                    0,
                    &mut ptr,
                    std::ptr::null_mut(),
                    0,
                );
                if bmp.is_null() || ptr.is_null() {
                    return false;
                }
                self.old_bmp = SelectObject(self.hdc, bmp);
                self.hbmp = bmp;
                self.bits = ptr as *mut u8;
                self.w = next_w;
                self.h = next_h;
            }
            true
        }

        fn font(&mut self, size_px: i32, bold: bool) -> Hfont {
            let key = (size_px.clamp(9, 48), bold);
            if let Some(&f) = self.fonts.get(&key) {
                return f;
            }
            let face: Vec<u16> = "Yu Gothic UI\0".encode_utf16().collect();
            let weight = if bold { 600 } else { 400 };
            // SAFETY: Face name is null-terminated UTF-16; handle is freed in Drop.
            let hfont = unsafe {
                CreateFontW(
                    -key.0,
                    0,
                    0,
                    0,
                    weight,
                    0,
                    0,
                    0,
                    DEFAULT_CHARSET,
                    0,
                    0,
                    ANTIALIASED_QUALITY,
                    0,
                    face.as_ptr(),
                )
            };
            self.fonts.insert(key, hfont);
            hfont
        }

        #[allow(clippy::too_many_arguments)]
        pub fn draw(
            &mut self,
            canvas: &mut [u8],
            canvas_w: u32,
            canvas_h: u32,
            x: i32,
            y: i32,
            max_w: i32,
            h: i32,
            text: &str,
            size_px: i32,
            bold: bool,
            color: [u8; 4],
            center_x: bool,
        ) {
            let draw_w = max_w.clamp(1, 1600);
            let draw_h = h.clamp(1, 200);
            if !self.ensure_surface(draw_w, draw_h) {
                return;
            }
            let wide: Vec<u16> = text.encode_utf16().collect();
            let hfont = self.font(size_px, bold);
            let stride = (self.w as usize) * 4;
            // SAFETY: `self.bits` covers `self.w * self.h * 4` bytes of DIB memory.
            unsafe {
                // Zero only the rows we will draw into.
                for row in 0..draw_h as usize {
                    std::ptr::write_bytes(self.bits.add(row * stride), 0, draw_w as usize * 4);
                }
                let prev = SelectObject(self.hdc, hfont);
                let mut rc = Rect {
                    left: 0,
                    top: 0,
                    right: draw_w,
                    bottom: draw_h,
                };
                let flags = DT_SINGLELINE
                    | DT_VCENTER
                    | DT_NOPREFIX
                    | DT_END_ELLIPSIS
                    | if center_x { DT_CENTER } else { DT_LEFT };
                DrawTextW(self.hdc, wide.as_ptr(), wide.len() as i32, &mut rc, flags);
                GdiFlush();
                SelectObject(self.hdc, prev);

                let cw = canvas_w as i32;
                let ch = canvas_h as i32;
                let alpha_scale = color[3] as u32;
                for row in 0..draw_h {
                    let dy = y + row;
                    if dy < 0 || dy >= ch {
                        continue;
                    }
                    let src_row = self.bits.add(row as usize * stride);
                    let dst_row = (dy as usize) * (canvas_w as usize) * 4;
                    for col in 0..draw_w {
                        let dx = x + col;
                        if dx < 0 || dx >= cw {
                            continue;
                        }
                        let s = src_row.add(col as usize * 4);
                        // Grayscale antialiased white-on-black coverage.
                        let cov = (*s).max(*s.add(1)).max(*s.add(2)) as u32;
                        if cov == 0 {
                            continue;
                        }
                        let a = (cov * alpha_scale + 127) / 255;
                        let inv = 255 - a;
                        let idx = dst_row + (dx as usize) * 4;
                        canvas[idx] = ((color[0] as u32 * a + canvas[idx] as u32 * inv + 127) / 255) as u8;
                        canvas[idx + 1] =
                            ((color[1] as u32 * a + canvas[idx + 1] as u32 * inv + 127) / 255) as u8;
                        canvas[idx + 2] =
                            ((color[2] as u32 * a + canvas[idx + 2] as u32 * inv + 127) / 255) as u8;
                        canvas[idx + 3] = canvas[idx + 3].max(a as u8);
                    }
                }
            }
        }
    }

    impl Drop for GdiRasterizer {
        fn drop(&mut self) {
            // SAFETY: Frees all GDI handles allocated by this instance.
            unsafe {
                for &f in self.fonts.values() {
                    if !f.is_null() {
                        DeleteObject(f);
                    }
                }
                if !self.hbmp.is_null() {
                    SelectObject(self.hdc, self.old_bmp);
                    DeleteObject(self.hbmp);
                }
                if !self.hdc.is_null() {
                    DeleteDC(self.hdc);
                }
            }
        }
    }
}

#[cfg(windows)]
use win_gdi::GdiRasterizer;

#[cfg(not(windows))]
#[allow(clippy::too_many_arguments)]
fn fallback_draw(
    canvas: &mut [u8],
    canvas_w: u32,
    canvas_h: u32,
    x: i32,
    y: i32,
    max_w: i32,
    h: i32,
    text: &str,
    size_px: i32,
    color: [u8; 4],
    center_x: bool,
) {
    let scale = (size_px / 8).clamp(1, 3);
    let glyph_w = 6 * scale;
    let glyph_h = 7 * scale;
    let total_w = (text.chars().count() as i32) * glyph_w;
    let mut cx = if center_x && total_w < max_w {
        x + (max_w - total_w) / 2
    } else {
        x
    };
    let cy = y + (h - glyph_h) / 2;
    let a = color[3] as u32;
    let inv = 255 - a;
    for ch in text.chars() {
        if cx + glyph_w > x + max_w {
            break;
        }
        let rows = glyph_5x7(ch);
        for (ry, bits) in rows.iter().enumerate() {
            for rx in 0..5 {
                if (bits >> (4 - rx)) & 1 == 0 {
                    continue;
                }
                for sy in 0..scale {
                    let py = cy + ry as i32 * scale + sy;
                    if py < 0 || py >= canvas_h as i32 {
                        continue;
                    }
                    for sx in 0..scale {
                        let px = cx + rx * scale + sx;
                        if px < 0 || px >= canvas_w as i32 {
                            continue;
                        }
                        let idx = (py as usize * canvas_w as usize + px as usize) * 4;
                        canvas[idx] = ((color[0] as u32 * a + canvas[idx] as u32 * inv) / 255) as u8;
                        canvas[idx + 1] =
                            ((color[1] as u32 * a + canvas[idx + 1] as u32 * inv) / 255) as u8;
                        canvas[idx + 2] =
                            ((color[2] as u32 * a + canvas[idx + 2] as u32 * inv) / 255) as u8;
                        canvas[idx + 3] = canvas[idx + 3].max(color[3]);
                    }
                }
            }
        }
        cx += glyph_w;
    }
}

#[cfg(not(windows))]
fn glyph_5x7(c: char) -> [u8; 7] {
    match c.to_ascii_uppercase() {
        '0' => [0x0e, 0x11, 0x13, 0x15, 0x19, 0x11, 0x0e],
        '1' => [0x04, 0x0c, 0x04, 0x04, 0x04, 0x04, 0x0e],
        '2' => [0x0e, 0x11, 0x01, 0x06, 0x08, 0x10, 0x1f],
        '3' => [0x0e, 0x11, 0x01, 0x06, 0x01, 0x11, 0x0e],
        '4' => [0x02, 0x06, 0x0a, 0x12, 0x1f, 0x02, 0x02],
        '5' => [0x1f, 0x10, 0x1e, 0x01, 0x01, 0x11, 0x0e],
        '6' => [0x06, 0x08, 0x10, 0x1e, 0x11, 0x11, 0x0e],
        '7' => [0x1f, 0x01, 0x02, 0x04, 0x08, 0x08, 0x08],
        '8' => [0x0e, 0x11, 0x11, 0x0e, 0x11, 0x11, 0x0e],
        '9' => [0x0e, 0x11, 0x11, 0x0f, 0x01, 0x02, 0x0c],
        'A' => [0x0e, 0x11, 0x11, 0x1f, 0x11, 0x11, 0x11],
        'B' => [0x1e, 0x11, 0x11, 0x1e, 0x11, 0x11, 0x1e],
        'C' => [0x0e, 0x11, 0x10, 0x10, 0x10, 0x11, 0x0e],
        'D' => [0x1c, 0x12, 0x11, 0x11, 0x11, 0x12, 0x1c],
        'E' => [0x1f, 0x10, 0x10, 0x1e, 0x10, 0x10, 0x1f],
        'F' => [0x1f, 0x10, 0x10, 0x1e, 0x10, 0x10, 0x10],
        'G' => [0x0e, 0x11, 0x10, 0x17, 0x11, 0x11, 0x0f],
        'H' => [0x11, 0x11, 0x11, 0x1f, 0x11, 0x11, 0x11],
        'I' => [0x0e, 0x04, 0x04, 0x04, 0x04, 0x04, 0x0e],
        'J' => [0x07, 0x02, 0x02, 0x02, 0x12, 0x12, 0x0c],
        'K' => [0x11, 0x12, 0x14, 0x18, 0x14, 0x12, 0x11],
        'L' => [0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x1f],
        'M' => [0x11, 0x1b, 0x15, 0x11, 0x11, 0x11, 0x11],
        'N' => [0x11, 0x19, 0x15, 0x13, 0x11, 0x11, 0x11],
        'O' => [0x0e, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0e],
        'P' => [0x1e, 0x11, 0x11, 0x1e, 0x10, 0x10, 0x10],
        'Q' => [0x0e, 0x11, 0x11, 0x11, 0x15, 0x12, 0x0d],
        'R' => [0x1e, 0x11, 0x11, 0x1e, 0x14, 0x12, 0x11],
        'S' => [0x0f, 0x10, 0x10, 0x0e, 0x01, 0x01, 0x1e],
        'T' => [0x1f, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04],
        'U' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0e],
        'V' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x0a, 0x04],
        'W' => [0x11, 0x11, 0x11, 0x11, 0x15, 0x1b, 0x11],
        'X' => [0x11, 0x11, 0x0a, 0x04, 0x0a, 0x11, 0x11],
        'Y' => [0x11, 0x11, 0x0a, 0x04, 0x04, 0x04, 0x04],
        'Z' => [0x1f, 0x01, 0x02, 0x04, 0x08, 0x10, 0x1f],
        '+' => [0x00, 0x04, 0x04, 0x1f, 0x04, 0x04, 0x00],
        '-' => [0x00, 0x00, 0x00, 0x1f, 0x00, 0x00, 0x00],
        '.' => [0x00, 0x00, 0x00, 0x00, 0x00, 0x0c, 0x0c],
        ':' => [0x00, 0x0c, 0x0c, 0x00, 0x0c, 0x0c, 0x00],
        '/' => [0x01, 0x02, 0x02, 0x04, 0x08, 0x08, 0x10],
        '%' => [0x19, 0x1a, 0x02, 0x04, 0x08, 0x0b, 0x13],
        ' ' => [0x00; 7],
        _ => [0x00, 0x0e, 0x0e, 0x0e, 0x0e, 0x0e, 0x00],
    }
}
