use image::RgbaImage;

use crate::screenshot::monitor::MonitorInfo;
use crate::screenshot::selection::RectPx;
use crate::screenshot::types::ShotError;

#[cfg(windows)]
pub fn select_region(monitor: &MonitorInfo, image: &RgbaImage) -> Result<Option<RectPx>, ShotError> {
    imp::select_region(monitor, image)
}

#[cfg(windows)]
pub fn cancel_active() -> Result<(), ShotError> {
    imp::cancel_active()
}

#[cfg(not(windows))]
pub fn cancel_active() -> Result<(), ShotError> {
    Err(ShotError::overlay("native selection overlay is only available on Windows"))
}

#[cfg(not(windows))]
pub fn select_region(_monitor: &MonitorInfo, _image: &RgbaImage) -> Result<Option<RectPx>, ShotError> {
    Err(ShotError::overlay("native selection overlay is only available on Windows"))
}

#[cfg(windows)]
mod imp {
    use std::mem::size_of;
    use std::sync::atomic::{AtomicIsize, AtomicU32, Ordering};

    use image::RgbaImage;
    use windows::core::{w, PCWSTR};
    use windows::Win32::Foundation::{
        COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM,
    };
    use windows::Win32::Graphics::Gdi::{
        BeginPaint, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, CreatePen, DeleteDC,
        DeleteObject, DrawTextW, EndPaint, GetDC, GetStockObject, InvalidateRect, Rectangle,
        ReleaseDC, SelectObject, SetBkMode, SetTextColor, StretchDIBits, UpdateWindow,
        BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, DT_CENTER, DT_SINGLELINE, DT_TOP,
        HBRUSH, HBITMAP, HDC, HGDIOBJ, NULL_BRUSH, PS_SOLID, SRCCOPY, TRANSPARENT,
    };
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture, SetFocus};
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW,
        GetWindowLongPtrW, LoadCursorW, PostMessageW, PostQuitMessage, RegisterClassExW,
        SetForegroundWindow, SetWindowLongPtrW, ShowWindow, TranslateMessage, UnregisterClassW,
        CREATESTRUCTW, CS_DBLCLKS, CS_HREDRAW, CS_VREDRAW, GWLP_USERDATA, IDC_CROSS, MSG, SW_SHOW,
        WM_CLOSE, WM_DESTROY, WM_ERASEBKGND, WM_KEYDOWN, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN,
        WM_LBUTTONUP, WM_MOUSEMOVE, WM_NCCREATE, WM_PAINT, WM_RBUTTONDOWN, WNDCLASSEXW,
        WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP, WS_VISIBLE,
    };

    use crate::screenshot::monitor::MonitorInfo;
    use crate::screenshot::platform;
    use crate::screenshot::selection::{normalize_selection, RectPx};
    use crate::screenshot::types::ShotError;

    const VK_RETURN: usize = 0x0D;
    const VK_ESCAPE: usize = 0x1B;
    const DRAG_THRESHOLD: i32 = 2;
    const ACCENT_COLOR: COLORREF = COLORREF(0x00FF8C9A);
    static CLASS_COUNTER: AtomicU32 = AtomicU32::new(0);
    static ACTIVE_HWND: AtomicIsize = AtomicIsize::new(0);

    pub fn cancel_active() -> Result<(), ShotError> {
        let raw = ACTIVE_HWND.load(Ordering::SeqCst);
        if raw == 0 {
            return Err(ShotError::busy("no active screenshot selection"));
        }
        let hwnd = HWND(raw as *mut core::ffi::c_void);
        unsafe { PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)) }
            .map_err(|e| ShotError::overlay(format!("cancel overlay window: {e}")))
    }

    struct OverlayState {
        width: i32,
        height: i32,
        normal: Vec<u8>,
        dark: Vec<u8>,
        mem_dc: HDC,
        mem_bitmap: HBITMAP,
        old_bitmap: HGDIOBJ,
        selection: Option<RectPx>,
        dragging: bool,
        drag_moved: bool,
        drag_start: (i32, i32),
        result: Option<Option<RectPx>>,
    }

    impl OverlayState {
        fn new(width: i32, height: i32, normal: Vec<u8>, dark: Vec<u8>) -> Result<Self, ShotError> {
            unsafe {
                let screen_dc = GetDC(None);
                if screen_dc.is_invalid() {
                    return Err(ShotError::overlay("GetDC failed"));
                }
                let mem_dc = CreateCompatibleDC(Some(screen_dc));
                let mem_bitmap = CreateCompatibleBitmap(screen_dc, width, height);
                ReleaseDC(None, screen_dc);
                if mem_dc.is_invalid() || mem_bitmap.is_invalid() {
                    if !mem_dc.is_invalid() {
                        let _ = DeleteDC(mem_dc);
                    }
                    return Err(ShotError::overlay("create overlay memory bitmap failed"));
                }
                let old_bitmap = SelectObject(mem_dc, HGDIOBJ(mem_bitmap.0));
                Ok(Self {
                    width,
                    height,
                    normal,
                    dark,
                    mem_dc,
                    mem_bitmap,
                    old_bitmap,
                    selection: None,
                    dragging: false,
                    drag_moved: false,
                    drag_start: (0, 0),
                    result: None,
                })
            }
        }
    }

    impl Drop for OverlayState {
        fn drop(&mut self) {
            unsafe {
                SelectObject(self.mem_dc, self.old_bitmap);
                let _ = DeleteObject(HGDIOBJ(self.mem_bitmap.0));
                let _ = DeleteDC(self.mem_dc);
            }
        }
    }

    fn prepare_pixels(image: &RgbaImage) -> (Vec<u8>, Vec<u8>) {
        let raw = image.as_raw();
        let mut normal = Vec::with_capacity(raw.len());
        let mut dark = Vec::with_capacity(raw.len());
        for px in raw.chunks_exact(4) {
            normal.extend_from_slice(&[px[2], px[1], px[0], 255]);
            let r = (px[0] as u16 * 140 / 255) as u8;
            let g = (px[1] as u16 * 140 / 255) as u8;
            let b = (px[2] as u16 * 140 / 255) as u8;
            dark.extend_from_slice(&[b, g, r, 255]);
        }
        (normal, dark)
    }

    fn bitmap_info(width: i32, height: i32) -> BITMAPINFO {
        let mut info = BITMAPINFO::default();
        info.bmiHeader = BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width,
            biHeight: -height,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        };
        info
    }

    fn lparam_point(lparam: LPARAM) -> (i32, i32) {
        let x = (lparam.0 & 0xFFFF) as i16 as i32;
        let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
        (x, y)
    }

    fn state_from_hwnd<'a>(hwnd: HWND) -> Option<&'a mut OverlayState> {
        unsafe {
            let pointer = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut OverlayState;
            if pointer.is_null() {
                None
            } else {
                Some(&mut *pointer)
            }
        }
    }

    fn finish_and_destroy(hwnd: HWND, result: Option<RectPx>) {
        if let Some(state) = state_from_hwnd(hwnd) {
            state.result = Some(result);
        }
        unsafe {
            let _ = DestroyWindow(hwnd);
        }
    }

    unsafe fn draw_text(hdc: HDC, text: &str, rect: &RECT, color: COLORREF) {
        let wide: Vec<u16> = text.encode_utf16().collect();
        let format = DT_CENTER | DT_TOP | DT_SINGLELINE;
        SetBkMode(hdc, TRANSPARENT);
        SetTextColor(hdc, COLORREF(0));
        let mut shadow = wide.clone();
        let mut shadow_rect = RECT {
            left: rect.left + 1,
            top: rect.top + 1,
            right: rect.right + 1,
            bottom: rect.bottom + 1,
        };
        DrawTextW(hdc, &mut shadow, &mut shadow_rect, format);
        SetTextColor(hdc, color);
        let mut foreground = wide;
        let mut text_rect = *rect;
        DrawTextW(hdc, &mut foreground, &mut text_rect, format);
    }

    unsafe fn paint(hwnd: HWND, state: &mut OverlayState) {
        let mut paint = windows::Win32::Graphics::Gdi::PAINTSTRUCT::default();
        let hdc = BeginPaint(hwnd, &mut paint);
        let info = bitmap_info(state.width, state.height);

        StretchDIBits(
            state.mem_dc,
            0,
            0,
            state.width,
            state.height,
            0,
            0,
            state.width,
            state.height,
            Some(state.dark.as_ptr() as *const core::ffi::c_void),
            &info,
            DIB_RGB_COLORS,
            SRCCOPY,
        );

        if let Some(selection) = state.selection {
            StretchDIBits(
                state.mem_dc,
                selection.x,
                selection.y,
                selection.width as i32,
                selection.height as i32,
                selection.x,
                selection.y,
                selection.width as i32,
                selection.height as i32,
                Some(state.normal.as_ptr() as *const core::ffi::c_void),
                &info,
                DIB_RGB_COLORS,
                SRCCOPY,
            );
            let pen = CreatePen(PS_SOLID, 2, ACCENT_COLOR);
            let old_pen = SelectObject(state.mem_dc, HGDIOBJ(pen.0));
            let old_brush = SelectObject(state.mem_dc, GetStockObject(NULL_BRUSH));
            let _ = Rectangle(
                state.mem_dc,
                selection.x - 1,
                selection.y - 1,
                selection.x + selection.width as i32 + 1,
                selection.y + selection.height as i32 + 1,
            );
            SelectObject(state.mem_dc, old_brush);
            SelectObject(state.mem_dc, old_pen);
            let _ = DeleteObject(HGDIOBJ(pen.0));
        }

        let hint = "拖动鼠标框选截图区域 · Enter/双击确认 · Esc/右键取消";
        let hint_rect = RECT {
            left: 0,
            top: 18,
            right: state.width,
            bottom: 48,
        };
        draw_text(state.mem_dc, hint, &hint_rect, COLORREF(0x00FF_FFFF));

        if let Some(selection) = state.selection {
            let label = format!("{} × {} px", selection.width, selection.height);
            let label_rect = RECT {
                left: selection.x.max(0) + 8,
                top: (selection.y + selection.height as i32 - 30).max(selection.y),
                right: (selection.x + selection.width as i32).min(state.width),
                bottom: selection.y + selection.height as i32,
            };
            if label_rect.right > label_rect.left && label_rect.bottom > label_rect.top {
                let mut inner = label_rect;
                inner.left = selection.x.max(0) + 8;
                draw_text(state.mem_dc, &label, &inner, COLORREF(0x00FF_FFFF));
            }
        }

        let _ = BitBlt(
            hdc,
            0,
            0,
            state.width,
            state.height,
            Some(state.mem_dc),
            0,
            0,
            SRCCOPY,
        );
        let _ = EndPaint(hwnd, &paint);
    }

    unsafe extern "system" fn wnd_proc(
        hwnd: HWND,
        message: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        match message {
            WM_NCCREATE => {
                let create = &*(lparam.0 as *const CREATESTRUCTW);
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, create.lpCreateParams as isize);
                LRESULT(1)
            }
            WM_ERASEBKGND => LRESULT(1),
            WM_PAINT => {
                if let Some(state) = state_from_hwnd(hwnd) {
                    paint(hwnd, state);
                }
                LRESULT(0)
            }
            WM_LBUTTONDOWN => {
                if let Some(state) = state_from_hwnd(hwnd) {
                    let point = lparam_point(lparam);
                    state.dragging = true;
                    state.drag_moved = false;
                    state.drag_start = point;
                    let _ = SetCapture(hwnd);
                }
                LRESULT(0)
            }
            WM_MOUSEMOVE => {
                if let Some(state) = state_from_hwnd(hwnd) {
                    if state.dragging {
                        let point = lparam_point(lparam);
                        let dx = (point.0 - state.drag_start.0).abs();
                        let dy = (point.1 - state.drag_start.1).abs();
                        if dx >= DRAG_THRESHOLD || dy >= DRAG_THRESHOLD {
                            state.drag_moved = true;
                            state.selection = normalize_selection(
                                state.drag_start.0,
                                state.drag_start.1,
                                point.0,
                                point.1,
                                state.width as u32,
                                state.height as u32,
                            );
                            let _ = InvalidateRect(Some(hwnd), None, false);
                        }
                    }
                }
                LRESULT(0)
            }
            WM_LBUTTONUP => {
                if let Some(state) = state_from_hwnd(hwnd) {
                    state.dragging = false;
                    let _ = ReleaseCapture();
                    let _ = InvalidateRect(Some(hwnd), None, false);
                }
                LRESULT(0)
            }
            WM_LBUTTONDBLCLK => {
                let result = state_from_hwnd(hwnd).and_then(|state| {
                    if state.selection.is_some() {
                        state.selection
                    } else {
                        None
                    }
                });
                if result.is_some() {
                    finish_and_destroy(hwnd, result);
                }
                LRESULT(0)
            }
            WM_RBUTTONDOWN | WM_CLOSE => {
                finish_and_destroy(hwnd, None);
                LRESULT(0)
            }
            WM_KEYDOWN => {
                let virtual_key = wparam.0;
                if virtual_key == VK_ESCAPE {
                    finish_and_destroy(hwnd, None);
                } else if virtual_key == VK_RETURN {
                    let result = state_from_hwnd(hwnd).and_then(|state| state.selection);
                    if result.is_some() {
                        finish_and_destroy(hwnd, result);
                    }
                }
                LRESULT(0)
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, message, wparam, lparam),
        }
    }

    pub fn select_region(
        monitor: &MonitorInfo,
        image: &RgbaImage,
    ) -> Result<Option<RectPx>, ShotError> {
        platform::prepare_overlay_thread();
        let width = image.width() as i32;
        let height = image.height() as i32;
        if width <= 0 || height <= 0 {
            return Err(ShotError::overlay("empty capture image"));
        }
        let (normal, dark) = prepare_pixels(image);
        let state = OverlayState::new(width, height, normal, dark)?;

        unsafe {
            let module = GetModuleHandleW(None)
                .map_err(|e| ShotError::overlay(format!("get module handle: {e}")))?;
            let instance = HINSTANCE(module.0);
            let class_name: Vec<u16> = format!(
                "XiaoToolsShotOverlay{}",
                CLASS_COUNTER.fetch_add(1, Ordering::Relaxed)
            )
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
            let cursor = LoadCursorW(None, IDC_CROSS)
                .map_err(|e| ShotError::overlay(format!("load cursor: {e}")))?;
            let window_class = WNDCLASSEXW {
                cbSize: size_of::<WNDCLASSEXW>() as u32,
                style: CS_HREDRAW | CS_VREDRAW | CS_DBLCLKS,
                lpfnWndProc: Some(wnd_proc),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: instance,
                hIcon: Default::default(),
                hCursor: cursor,
                hbrBackground: HBRUSH::default(),
                lpszMenuName: PCWSTR::null(),
                lpszClassName: PCWSTR(class_name.as_ptr()),
                hIconSm: Default::default(),
            };
            if RegisterClassExW(&window_class) == 0 {
                return Err(ShotError::overlay(format!(
                    "register overlay class: {}",
                    windows::core::Error::from_thread()
                )));
            }

            let state_pointer = Box::into_raw(Box::new(state));
            let hwnd = match CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
                PCWSTR(class_name.as_ptr()),
                w!("截图框选"),
                WS_POPUP | WS_VISIBLE,
                monitor.x,
                monitor.y,
                width,
                height,
                None,
                None,
                Some(instance),
                Some(state_pointer as *const core::ffi::c_void),
            ) {
                Ok(hwnd) => hwnd,
                Err(e) => {
                    drop(Box::from_raw(state_pointer));
                    let _ = UnregisterClassW(PCWSTR(class_name.as_ptr()), Some(instance));
                    return Err(ShotError::overlay(format!("create overlay window: {e}")));
                }
            };

            ACTIVE_HWND.store(hwnd.0 as isize, Ordering::SeqCst);
            let _ = ShowWindow(hwnd, SW_SHOW);
            let _ = UpdateWindow(hwnd);
            let _ = SetForegroundWindow(hwnd);
            let _ = SetFocus(Some(hwnd));

            let mut msg = MSG::default();
            let mut loop_result = Ok(());
            loop {
                let get = GetMessageW(&mut msg, None, 0, 0);
                if get.0 == 0 {
                    break;
                }
                if get.0 == -1 {
                    loop_result = Err(ShotError::overlay(format!(
                        "overlay message loop: {}",
                        windows::core::Error::from_thread()
                    )));
                    let _ = DestroyWindow(hwnd);
                    break;
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }

            ACTIVE_HWND.store(0, Ordering::SeqCst);
            let boxed = Box::from_raw(state_pointer);
            let result = boxed.result.unwrap_or(None);
            drop(boxed);
            let _ = UnregisterClassW(PCWSTR(class_name.as_ptr()), Some(instance));
            loop_result?;
            Ok(result)
        }
    }
}
