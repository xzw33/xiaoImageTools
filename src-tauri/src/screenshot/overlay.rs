use image::RgbaImage;

use crate::screenshot::monitor::MonitorInfo;
use crate::screenshot::selection::RectPx;
use crate::screenshot::types::{ScreenWindow, ShotError};

#[cfg(windows)]
pub fn select_region(
    monitor: &MonitorInfo,
    image: &RgbaImage,
    windows: &[ScreenWindow],
) -> Result<Option<RectPx>, ShotError> {
    imp::select_region(monitor, image, windows)
}

#[cfg(not(windows))]
pub fn select_region(
    _monitor: &MonitorInfo,
    _image: &RgbaImage,
    _windows: &[ScreenWindow],
) -> Result<Option<RectPx>, ShotError> {
    Err(ShotError::overlay("native selection overlay is only available on Windows"))
}

#[cfg(windows)]
pub fn cancel_active() -> Result<(), ShotError> {
    imp::cancel_active()
}

#[cfg(not(windows))]
pub fn cancel_active() -> Result<(), ShotError> {
    Err(ShotError::overlay("native selection overlay is only available on Windows"))
}

#[cfg(windows)]
mod imp {
    use std::mem::size_of;
    use std::sync::atomic::{AtomicIsize, AtomicU32, Ordering};
    use std::time::Instant;

    use image::RgbaImage;
    use windows::core::{w, PCWSTR};
    use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
    use windows::Win32::Graphics::Gdi::{
        BeginPaint, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, CreatePen, CreateSolidBrush,
        DeleteDC, DeleteObject, DrawTextW, EndPaint, FillRect, GetDC, GetStockObject,
        InvalidateRect, Rectangle, ReleaseDC, SelectObject, SetBkMode, SetTextColor,
        StretchDIBits, UpdateWindow, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS,
        DT_CENTER, DT_SINGLELINE, DT_VCENTER, HBRUSH, HBITMAP, HDC, HGDIOBJ, NULL_BRUSH, PS_SOLID,
        SRCCOPY, TRANSPARENT,
    };
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        ReleaseCapture, SetCapture, SetFocus,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW,
        GetWindowLongPtrW, KillTimer, LoadCursorW, MoveWindow, PostMessageW,
        PostQuitMessage, RegisterClassExW, SetCursor, SetForegroundWindow, SetTimer,
        SetWindowLongPtrW, ShowWindow, TranslateMessage, UnregisterClassW, CREATESTRUCTW,
        CS_DBLCLKS, CS_HREDRAW, CS_VREDRAW, GWLP_USERDATA, IDC_CROSS, IDC_HAND, IDC_SIZENS,
        IDC_SIZEWE, MSG, SW_SHOW, WM_CLOSE, WM_DESTROY, WM_ERASEBKGND, WM_KEYDOWN,
        WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_NCCREATE, WM_PAINT,
        WM_RBUTTONDOWN, WM_SETCURSOR, WM_SIZE, WM_TIMER, WNDCLASSEXW, WS_EX_TOOLWINDOW,
        WS_EX_TOPMOST, WS_POPUP, WS_VISIBLE,
    };

    use crate::screenshot::monitor::MonitorInfo;
    use crate::screenshot::platform;
    use crate::screenshot::selection::{normalize_selection, RectPx};
    use crate::screenshot::types::{ScreenWindow, ShotError};

    const VK_RETURN: usize = 0x0D;
    const VK_ESCAPE: usize = 0x1B;
    const DRAG_THRESHOLD: i32 = 3;
    const EDGE_HIT: i32 = 8;
    const MIN_SIZE: u32 = 8;
    const ANIMATION_MS: u128 = 280;
    const ANIMATION_SCALE: f32 = 1.07;
    const ACCENT_COLOR: COLORREF = COLORREF(0x00FF8C9A);
    const BUTTON_BG: COLORREF = COLORREF(0x0030364A);
    const WHITE: COLORREF = COLORREF(0x00FFFFFF);
    static CLASS_COUNTER: AtomicU32 = AtomicU32::new(0);
    static ACTIVE_HWND: AtomicIsize = AtomicIsize::new(0);

    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Edge {
        Left,
        Right,
        Top,
        Bottom,
    }

    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Mode {
        None,
        Pending,
        Draw,
        Move,
        Resize,
        Button,
    }

    #[derive(Clone, Copy, PartialEq, Eq)]
    enum AppButton {
        Cancel,
        Confirm,
    }

    struct OverlayState {
        width: i32,
        height: i32,
        view_width: i32,
        view_height: i32,
        normal: Vec<u8>,
        dark: Vec<u8>,
        mem_dc: HDC,
        mem_bitmap: HBITMAP,
        old_bitmap: HGDIOBJ,
        windows: Vec<ScreenWindow>,
        selection: Option<RectPx>,
        locked: bool,
        mode: Mode,
        edge: Option<Edge>,
        button_down: Option<AppButton>,
        hover_edge: Option<Edge>,
        hover_button: Option<AppButton>,
        drag_start: (i32, i32),
        origin: RectPx,
        drag_moved: bool,
        animating: bool,
        animation_start: Instant,
        center_x: i32,
        center_y: i32,
        result: Option<Option<RectPx>>,
    }

    impl OverlayState {
        fn new(
            width: i32,
            height: i32,
            alloc_width: i32,
            alloc_height: i32,
            normal: Vec<u8>,
            dark: Vec<u8>,
            windows: Vec<ScreenWindow>,
            center_x: i32,
            center_y: i32,
        ) -> Result<Self, ShotError> {
            unsafe {
                let screen_dc = GetDC(None);
                if screen_dc.is_invalid() {
                    return Err(ShotError::overlay("GetDC failed"));
                }
                let mem_dc = CreateCompatibleDC(Some(screen_dc));
                let mem_bitmap = CreateCompatibleBitmap(screen_dc, alloc_width, alloc_height);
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
                    view_width: alloc_width,
                    view_height: alloc_height,
                    normal,
                    dark,
                    mem_dc,
                    mem_bitmap,
                    old_bitmap,
                    windows,
                    selection: None,
                    locked: false,
                    mode: Mode::None,
                    edge: None,
                    button_down: None,
                    hover_edge: None,
                    hover_button: None,
                    drag_start: (0, 0),
                    origin: RectPx {
                        x: 0,
                        y: 0,
                        width: 0,
                        height: 0,
                    },
                    drag_moved: false,
                    animating: true,
                    animation_start: Instant::now(),
                    center_x,
                    center_y,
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

    pub fn cancel_active() -> Result<(), ShotError> {
        let raw = ACTIVE_HWND.load(Ordering::SeqCst);
        if raw == 0 {
            return Err(ShotError::busy("no active screenshot selection"));
        }
        let hwnd = HWND(raw as *mut core::ffi::c_void);
        unsafe { PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)) }
            .map_err(|e| ShotError::overlay(format!("cancel overlay window: {e}")))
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

    fn point_in_rect(point: (i32, i32), rect: RectPx) -> bool {
        point.0 >= rect.x
            && point.0 <= rect.x + rect.width as i32
            && point.1 >= rect.y
            && point.1 <= rect.y + rect.height as i32
    }

    fn logical_point(lparam: LPARAM, state: &OverlayState) -> (i32, i32) {
        let client_x = (lparam.0 & 0xFFFF) as i16 as i32;
        let client_y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
        let x = client_x * state.width / state.view_width.max(1);
        let y = client_y * state.height / state.view_height.max(1);
        (
            x.max(0).min(state.width),
            y.max(0).min(state.height),
        )
    }

    fn display_rect(rect: RectPx, state: &OverlayState) -> (i32, i32, i32, i32) {
        let sx = state.view_width as f32 / state.width.max(1) as f32;
        let sy = state.view_height as f32 / state.height.max(1) as f32;
        (
            (rect.x as f32 * sx).round() as i32,
            (rect.y as f32 * sy).round() as i32,
            (rect.width as f32 * sx).round() as i32,
            (rect.height as f32 * sy).round() as i32,
        )
    }

    fn full_selection(state: &OverlayState) -> RectPx {
        RectPx {
            x: 0,
            y: 0,
            width: state.width as u32,
            height: state.height as u32,
        }
    }

    /// 悬浮选择最上层窗口；鼠标不在任何应用窗口上时选择整块显示器。
    fn hover_selection(state: &OverlayState, point: (i32, i32)) -> RectPx {
        for window in &state.windows {
            if point_in_rect(point, window.rect) {
                return window.rect;
            }
        }
        full_selection(state)
    }

    fn button_rects(state: &OverlayState) -> Option<(RectPx, RectPx)> {
        let selection = state.selection?;
        const BUTTON_W: i32 = 78;
        const BUTTON_H: i32 = 26;
        const MARGIN: i32 = 8;
        if selection.width < (BUTTON_W * 2 + MARGIN * 2) as u32
            || selection.height < (BUTTON_H + MARGIN * 2) as u32
        {
            return None;
        }
        let right = selection.x + selection.width as i32;
        let bottom = selection.y + selection.height as i32;
        let y = (bottom - MARGIN - BUTTON_H).max(selection.y + MARGIN);
        let cancel_x = (right - MARGIN - BUTTON_W * 2 - 6).max(selection.x + MARGIN);
        let confirm_x = (right - MARGIN - BUTTON_W).max(selection.x + MARGIN);
        Some((
            RectPx {
                x: cancel_x,
                y,
                width: BUTTON_W as u32,
                height: BUTTON_H as u32,
            },
            RectPx {
                x: confirm_x,
                y,
                width: BUTTON_W as u32,
                height: BUTTON_H as u32,
            },
        ))
    }

    fn detect_edge(sel: RectPx, point: (i32, i32)) -> Option<Edge> {
        let right = sel.x + sel.width as i32;
        let bottom = sel.y + sel.height as i32;
        let within_y = point.1 >= sel.y - EDGE_HIT && point.1 <= bottom + EDGE_HIT;
        let within_x = point.0 >= sel.x - EDGE_HIT && point.0 <= right + EDGE_HIT;
        let mut candidates: Vec<(Edge, i32)> = Vec::new();
        if within_y {
            candidates.push((Edge::Left, (point.0 - sel.x).abs()));
            candidates.push((Edge::Right, (point.0 - right).abs()));
        }
        if within_x {
            candidates.push((Edge::Top, (point.1 - sel.y).abs()));
            candidates.push((Edge::Bottom, (point.1 - bottom).abs()));
        }
        candidates.sort_by_key(|(_, distance)| *distance);
        candidates
            .into_iter()
            .find(|(_, distance)| *distance <= EDGE_HIT)
            .map(|(edge, _)| edge)
    }

    fn resize_selection(origin: RectPx, edge: Edge, point: (i32, i32), state: &OverlayState) -> RectPx {
        let mut rect = origin;
        let min = MIN_SIZE as i32;
        match edge {
            Edge::Left => {
                let right = origin.x + origin.width as i32;
                let x = point.0.max(0).min(right - min);
                rect.x = x;
                rect.width = (right - x) as u32;
            }
            Edge::Right => {
                let x = point
                    .0
                    .min(state.width)
                    .max(origin.x + min);
                rect.width = (x - origin.x) as u32;
            }
            Edge::Top => {
                let bottom = origin.y + origin.height as i32;
                let y = point.1.max(0).min(bottom - min);
                rect.y = y;
                rect.height = (bottom - y) as u32;
            }
            Edge::Bottom => {
                let y = point
                    .1
                    .min(state.height)
                    .max(origin.y + min);
                rect.height = (y - origin.y) as u32;
            }
        }
        rect
    }

    fn move_selection(origin: RectPx, delta: (i32, i32), state: &OverlayState) -> RectPx {
        let max_x = state.width - origin.width as i32;
        let max_y = state.height - origin.height as i32;
        RectPx {
            x: (origin.x + delta.0).max(0).min(max_x.max(0)),
            y: (origin.y + delta.1).max(0).min(max_y.max(0)),
            width: origin.width,
            height: origin.height,
        }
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
        let format = DT_CENTER | DT_VCENTER | DT_SINGLELINE;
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

    unsafe fn draw_button(hdc: HDC, rect: (i32, i32, i32, i32), text: &str, active: bool) {
        let (x, y, width, height) = rect;
        let area = RECT {
            left: x,
            top: y,
            right: x + width,
            bottom: y + height,
        };
        let brush = CreateSolidBrush(if active {
            COLORREF(0x008477F0)
        } else {
            BUTTON_BG
        });
        FillRect(hdc, &area, brush);
        let _ = DeleteObject(HGDIOBJ(brush.0));
        draw_text(hdc, text, &area, WHITE);
    }

    unsafe fn paint(hwnd: HWND, state: &mut OverlayState) {
        let mut paint = windows::Win32::Graphics::Gdi::PAINTSTRUCT::default();
        let hdc = BeginPaint(hwnd, &mut paint);
        // BITMAPINFO 描述的是源像素缓冲（始终为逻辑截图尺寸），
        // 缩放动画期间目标窗口尺寸会变化，不能拿 view 尺寸当源尺寸。
        let info = bitmap_info(state.width, state.height);

        StretchDIBits(
            state.mem_dc,
            0,
            0,
            state.view_width,
            state.view_height,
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
            let (x, y, width, height) = display_rect(selection, state);
            StretchDIBits(
                state.mem_dc,
                x,
                y,
                width,
                height,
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
            let _ = Rectangle(state.mem_dc, x - 1, y - 1, x + width + 1, y + height + 1);
            SelectObject(state.mem_dc, old_brush);
            SelectObject(state.mem_dc, old_pen);
            let _ = DeleteObject(HGDIOBJ(pen.0));

            let handle_brush = CreateSolidBrush(ACCENT_COLOR);
            let handles = [
                (x + width / 2 - 10, y - 2, 20, 4),
                (x + width / 2 - 10, y + height - 2, 20, 4),
                (x - 2, y + height / 2 - 10, 4, 20),
                (x + width - 2, y + height / 2 - 10, 4, 20),
            ];
            for (hx, hy, hw, hh) in handles {
                let area = RECT {
                    left: hx,
                    top: hy,
                    right: hx + hw,
                    bottom: hy + hh,
                };
                FillRect(state.mem_dc, &area, handle_brush);
            }
            let _ = DeleteObject(HGDIOBJ(handle_brush.0));

            if let Some((cancel, confirm)) = button_rects(state) {
                draw_button(
                    state.mem_dc,
                    display_rect(cancel, state),
                    "取消 Esc",
                    state.button_down == Some(AppButton::Cancel)
                        || state.hover_button == Some(AppButton::Cancel),
                );
                draw_button(
                    state.mem_dc,
                    display_rect(confirm, state),
                    "完成 Enter",
                    state.button_down == Some(AppButton::Confirm)
                        || state.hover_button == Some(AppButton::Confirm),
                );
            }

            let label = format!("{} × {} px", selection.width, selection.height);
            // 尺寸标签放在选区左下角，避免与右下角的取消/完成按钮重叠。
            let label_width = 110.min(width / 2);
            let label_rect = RECT {
                left: x + 8,
                top: (y + height - 30).max(y),
                right: (x + 8 + label_width).min(x + width),
                bottom: y + height,
            };
            if label_rect.right > label_rect.left + 40 && label_rect.bottom > label_rect.top {
                draw_text(state.mem_dc, &label, &label_rect, WHITE);
            }
        }

        let hint = "移动鼠标选择应用窗口 · 单击选中 · 按住拖动框选 · Enter/双击确认 · Esc 取消";
        let hint_rect = RECT {
            left: 0,
            top: 18,
            right: state.view_width,
            bottom: 48,
        };
        draw_text(state.mem_dc, hint, &hint_rect, WHITE);

        let _ = BitBlt(
            hdc,
            0,
            0,
            state.view_width,
            state.view_height,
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
            WM_SIZE => {
                if let Some(state) = state_from_hwnd(hwnd) {
                    state.view_width = (lparam.0 & 0xFFFF) as u16 as i32;
                    state.view_height = ((lparam.0 >> 16) & 0xFFFF) as u16 as i32;
                    let _ = InvalidateRect(Some(hwnd), None, false);
                }
                LRESULT(0)
            }
            WM_TIMER => {
                let done = if let Some(state) = state_from_hwnd(hwnd) {
                    if !state.animating {
                        true
                    } else {
                        let elapsed = state.animation_start.elapsed().as_millis();
                        let progress = (elapsed as f32 / ANIMATION_MS as f32).min(1.0);
                        let eased = 1.0 - (1.0 - progress).powi(3);
                        let scale = ANIMATION_SCALE - (ANIMATION_SCALE - 1.0) * eased;
                        let width = (state.width as f32 * scale).round() as i32;
                        let height = (state.height as f32 * scale).round() as i32;
                        let x = state.center_x - width / 2;
                        let y = state.center_y - height / 2;
                        let _ = MoveWindow(hwnd, x, y, width, height, true);
                        if progress >= 1.0 {
                            state.animating = false;
                            let _ = KillTimer(Some(hwnd), 1);
                            let _ = MoveWindow(
                                hwnd,
                                state.center_x - state.width / 2,
                                state.center_y - state.height / 2,
                                state.width,
                                state.height,
                                true,
                            );
                        }
                        false
                    }
                } else {
                    true
                };
                if done {
                    let _ = KillTimer(Some(hwnd), 1);
                }
                LRESULT(0)
            }
            WM_PAINT => {
                if let Some(state) = state_from_hwnd(hwnd) {
                    paint(hwnd, state);
                }
                LRESULT(0)
            }
            WM_SETCURSOR => {
                let cursor = state_from_hwnd(hwnd).and_then(|state| {
                    if state.hover_button.is_some() {
                        Some(LoadCursorW(None, IDC_HAND).ok())
                    } else {
                        match state.hover_edge {
                            Some(Edge::Left) | Some(Edge::Right) => {
                                Some(LoadCursorW(None, IDC_SIZEWE).ok())
                            }
                            Some(Edge::Top) | Some(Edge::Bottom) => {
                                Some(LoadCursorW(None, IDC_SIZENS).ok())
                            }
                            None => None,
                        }
                    }
                });
                if let Some(Some(cursor)) = cursor {
                    SetCursor(Some(cursor));
                    return LRESULT(1);
                }
                DefWindowProcW(hwnd, message, wparam, lparam)
            }
            WM_LBUTTONDOWN => {
                let result = state_from_hwnd(hwnd).and_then(|state| {
                    if state.animating {
                        return None;
                    }
                    let point = logical_point(lparam, state);
                    let button = button_rects(state).and_then(|(cancel, confirm)| {
                        if point_in_rect(point, cancel) {
                            Some(AppButton::Cancel)
                        } else if point_in_rect(point, confirm) {
                            Some(AppButton::Confirm)
                        } else {
                            None
                        }
                    });
                    if let Some(button) = button {
                        state.button_down = Some(button);
                        state.mode = Mode::Button;
                        return Some(());
                    }
                    if let Some(selection) = state.selection {
                        if let Some(edge) = detect_edge(selection, point) {
                            state.mode = Mode::Resize;
                            state.edge = Some(edge);
                            state.drag_start = point;
                            state.origin = selection;
                            let _ = SetCapture(hwnd);
                            return Some(());
                        }
                        if state.locked && point_in_rect(point, selection) {
                            state.mode = Mode::Move;
                            state.drag_start = point;
                            state.origin = selection;
                            let _ = SetCapture(hwnd);
                            return Some(());
                        }
                    }
                    if state.locked {
                        state.locked = false;
                        state.selection = Some(hover_selection(state, point));
                    }
                    state.mode = Mode::Pending;
                    state.drag_start = point;
                    state.drag_moved = false;
                    let _ = SetCapture(hwnd);
                    Some(())
                });
                let _ = result;
                LRESULT(0)
            }
            WM_MOUSEMOVE => {
                if let Some(state) = state_from_hwnd(hwnd) {
                    if state.animating {
                        return LRESULT(0);
                    }
                    let point = logical_point(lparam, state);
                    if !state.locked && state.mode == Mode::None {
                        state.selection = Some(hover_selection(state, point));
                        state.hover_edge = None;
                        state.hover_button = None;
                        let _ = InvalidateRect(Some(hwnd), None, false);
                        return LRESULT(0);
                    }
                    match state.mode {
                        Mode::None => {
                            state.hover_edge = state.selection.and_then(|sel| detect_edge(sel, point));
                            state.hover_button = button_rects(state).and_then(|(cancel, confirm)| {
                                if point_in_rect(point, cancel) {
                                    Some(AppButton::Cancel)
                                } else if point_in_rect(point, confirm) {
                                    Some(AppButton::Confirm)
                                } else {
                                    None
                                }
                            });
                        }
                        Mode::Pending => {
                            let dx = (point.0 - state.drag_start.0).abs();
                            let dy = (point.1 - state.drag_start.1).abs();
                            if dx >= DRAG_THRESHOLD || dy >= DRAG_THRESHOLD {
                                state.mode = Mode::Draw;
                                state.drag_moved = true;
                            }
                        }
                        Mode::Draw => {}
                        Mode::Move => {
                            let delta = (point.0 - state.drag_start.0, point.1 - state.drag_start.1);
                            state.selection = Some(move_selection(state.origin, delta, state));
                        }
                        Mode::Resize => {
                            if let Some(edge) = state.edge {
                                let origin = state.origin;
                                state.selection = Some(resize_selection(origin, edge, point, state));
                            }
                        }
                        Mode::Button => {}
                    }
                    if state.mode == Mode::Draw {
                        let start = state.drag_start;
                        state.selection = normalize_selection(
                            start.0,
                            start.1,
                            point.0,
                            point.1,
                            state.width as u32,
                            state.height as u32,
                        );
                    }
                    if state.mode != Mode::None || state.locked {
                        let _ = InvalidateRect(Some(hwnd), None, false);
                    }
                }
                LRESULT(0)
            }
            WM_LBUTTONUP => {
                let mut finish: Option<Option<RectPx>> = None;
                if let Some(state) = state_from_hwnd(hwnd) {
                    match state.mode {
                        Mode::Button => {
                            let point = logical_point(lparam, state);
                            if let Some(button) = state.button_down {
                                let inside = button_rects(state).map(|(cancel, confirm)| {
                                    let rect = if button == AppButton::Cancel {
                                        cancel
                                    } else {
                                        confirm
                                    };
                                    point_in_rect(point, rect)
                                });
                                if inside == Some(true) {
                                    finish = Some(if button == AppButton::Confirm {
                                        state.selection
                                    } else {
                                        None
                                    });
                                }
                            }
                        }
                        Mode::Pending => {
                            let point = logical_point(lparam, state);
                            state.selection = Some(hover_selection(state, point));
                            state.locked = true;
                        }
                        Mode::Draw => {
                            if state
                                .selection
                                .map(|sel| sel.width < MIN_SIZE || sel.height < MIN_SIZE)
                                .unwrap_or(true)
                            {
                                let point = logical_point(lparam, state);
                                state.selection = Some(hover_selection(state, point));
                            }
                            state.locked = true;
                        }
                        Mode::Move | Mode::Resize => {
                            state.locked = true;
                        }
                        Mode::None => {}
                    }
                    state.mode = Mode::None;
                    state.edge = None;
                    state.button_down = None;
                    let _ = ReleaseCapture();
                    let _ = InvalidateRect(Some(hwnd), None, false);
                }
                if let Some(result) = finish {
                    finish_and_destroy(hwnd, result);
                }
                LRESULT(0)
            }
            WM_LBUTTONDBLCLK => {
                let result = state_from_hwnd(hwnd).and_then(|state| state.selection);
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
                let _ = KillTimer(Some(hwnd), 1);
                PostQuitMessage(0);
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, message, wparam, lparam),
        }
    }

    pub fn select_region(
        monitor: &MonitorInfo,
        image: &RgbaImage,
        windows: &[ScreenWindow],
    ) -> Result<Option<RectPx>, ShotError> {
        platform::prepare_overlay_thread();
        let width = image.width() as i32;
        let height = image.height() as i32;
        if width <= 0 || height <= 0 {
            return Err(ShotError::overlay("empty capture image"));
        }
        let start_width = (width as f32 * ANIMATION_SCALE).round() as i32;
        let start_height = (height as f32 * ANIMATION_SCALE).round() as i32;
        let center_x = monitor.x + width / 2;
        let center_y = monitor.y + height / 2;
        let (normal, dark) = prepare_pixels(image);
        let state = OverlayState::new(
            width,
            height,
            start_width,
            start_height,
            normal,
            dark,
            windows.to_vec(),
            center_x,
            center_y,
        )?;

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
                center_x - start_width / 2,
                center_y - start_height / 2,
                start_width,
                start_height,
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
            SetTimer(Some(hwnd), 1, 16, None);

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
