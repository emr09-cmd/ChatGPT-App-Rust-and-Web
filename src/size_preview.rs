//! A sample window you resize by dragging its edges to choose how big the
//! ChatGPT window should be, instead of typing numbers.

use std::{
    cell::RefCell,
    mem::{size_of, zeroed},
    ptr::{null, null_mut},
    sync::atomic::{AtomicBool, Ordering},
};

use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
    Graphics::Gdi::{
        BeginPaint, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, CreateFontIndirectW, CreatePen,
        CreateSolidBrush, DT_CENTER, DT_SINGLELINE, DT_VCENTER, DT_WORDBREAK, DeleteDC, DeleteObject, DrawTextW,
        EndPaint, FillRect, GetMonitorInfoW, GetStockObject, HDC, HFONT, HGDIOBJ, InvalidateRect,
        MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow, NULL_PEN, PAINTSTRUCT, PS_SOLID, RoundRect, SRCCOPY,
        SelectObject, SetBkMode, SetTextColor, TRANSPARENT,
    },
    System::LibraryLoader::GetModuleHandleW,
    UI::{
        HiDpi::{GetDpiForWindow, SystemParametersInfoForDpi},
        Input::KeyboardAndMouse::EnableWindow,
        WindowsAndMessaging::{
            BS_DEFPUSHBUTTON, BS_PUSHBUTTON, CS_HREDRAW, CS_VREDRAW, CreateWindowExW, DefWindowProcW, DestroyWindow,
            GetClientRect, GetWindowRect, IDC_ARROW, IDCANCEL, IDOK, LoadCursorW, MINMAXINFO, MoveWindow,
            NONCLIENTMETRICSW, RegisterClassW, SPI_GETNONCLIENTMETRICS, SW_SHOW, SendMessageW, SetForegroundWindow,
            ShowWindow, WM_CLOSE, WM_COMMAND, WM_DESTROY, WM_ERASEBKGND, WM_GETMINMAXINFO, WM_PAINT, WM_SETFONT,
            WM_SIZE, WNDCLASSW, WS_CAPTION, WS_CHILD, WS_CLIPCHILDREN, WS_OVERLAPPED, WS_SYSMENU, WS_TABSTOP,
            WS_THICKFRAME, WS_VISIBLE,
        },
    },
};

use crate::win::wide;

const CLASS_NAME: &str = "ChatGPTHotkey.SizePreview";

/// Smallest and largest window sizes the settings accept (in pixels at 100% scaling).
pub const MIN_WIDTH: u32 = 320;
pub const MIN_HEIGHT: u32 = 240;
pub const MAX_SIZE: u32 = 8000;

struct Preview {
    owner: HWND,
    font: HFONT,
    big_font: HFONT,
    ok: HWND,
    cancel: HWND,
}

thread_local! {
    static PREVIEW: RefCell<Option<Preview>> = const { RefCell::new(None) };
    static WINDOW: RefCell<HWND> = const { RefCell::new(null_mut()) };
}

static CLASS_REGISTERED: AtomicBool = AtomicBool::new(false);

/// The preview window handle, or null when it is not open. The main message
/// loop uses it so Tab, Enter and Esc work.
pub fn window() -> HWND {
    WINDOW.with(|window| window.try_borrow().map(|window| *window).unwrap_or(null_mut()))
}

/// Copies the handles out so no borrow is held across a Win32 call.
fn state() -> Option<(HWND, HFONT, HFONT, HWND, HWND)> {
    PREVIEW.with(|preview| {
        preview
            .try_borrow()
            .ok()
            .and_then(|preview| preview.as_ref().map(|p| (p.owner, p.font, p.big_font, p.ok, p.cancel)))
    })
}

fn rgb(r: u8, g: u8, b: u8) -> u32 {
    u32::from(r) | (u32::from(g) << 8) | (u32::from(b) << 16)
}

fn dpi_of(hwnd: HWND) -> i32 {
    (unsafe { GetDpiForWindow(hwnd) }.max(96)) as i32
}

/// Opens the sample window at `width` x `height` (pixels at 100% scaling),
/// centred on the monitor that `owner` is on. `owner` is disabled until the
/// sample window is closed.
pub fn open(owner: HWND, width: u32, height: u32) {
    let existing = window();
    if !existing.is_null() {
        unsafe {
            SetForegroundWindow(existing);
        }
        return;
    }

    unsafe {
        let instance = GetModuleHandleW(null());
        let class_name = wide(CLASS_NAME);

        if !CLASS_REGISTERED.swap(true, Ordering::Relaxed) {
            let mut class: WNDCLASSW = zeroed();
            class.style = CS_HREDRAW | CS_VREDRAW;
            class.lpfnWndProc = Some(window_proc);
            class.hInstance = instance;
            class.lpszClassName = class_name.as_ptr();
            class.hCursor = LoadCursorW(null_mut(), IDC_ARROW);
            class.hIcon = crate::load_icon_large();
            RegisterClassW(&class);
        }

        let dpi = dpi_of(owner);
        let scale = |value: i64| (value * i64::from(dpi) / 96) as i32;

        // Centre on the Settings window's monitor and never open larger than it.
        let monitor = MonitorFromWindow(owner, MONITOR_DEFAULTTONEAREST);
        let mut info: MONITORINFO = zeroed();
        info.cbSize = size_of::<MONITORINFO>() as u32;
        let work = if GetMonitorInfoW(monitor, &mut info) != 0 {
            info.rcWork
        } else {
            RECT { left: 0, top: 0, right: 1280, bottom: 720 }
        };
        let (available_w, available_h) = (work.right - work.left, work.bottom - work.top);
        let outer_w = scale(i64::from(width)).max(scale(i64::from(MIN_WIDTH))).min(available_w);
        let outer_h = scale(i64::from(height)).max(scale(i64::from(MIN_HEIGHT))).min(available_h);
        let x = work.left + (available_w - outer_w) / 2;
        let y = work.top + (available_h - outer_h) / 2;

        let title = wide("Drag the edges to set the window size");
        let hwnd = CreateWindowExW(
            0,
            class_name.as_ptr(),
            title.as_ptr(),
            WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_THICKFRAME | WS_CLIPCHILDREN,
            x,
            y,
            outer_w,
            outer_h,
            owner,
            null_mut(),
            instance,
            null(),
        );
        if hwnd.is_null() {
            return;
        }

        let (font, big_font) = create_fonts(dpi);
        let button = |text: &str, style: u32, id: i32| {
            let class = wide("BUTTON");
            let text = wide(text);
            let button = CreateWindowExW(
                0,
                class.as_ptr(),
                text.as_ptr(),
                WS_CHILD | WS_VISIBLE | WS_TABSTOP | style,
                0,
                0,
                10,
                10,
                hwnd,
                id as usize as *mut _,
                instance,
                null(),
            );
            if !font.is_null() {
                SendMessageW(button, WM_SETFONT, font as WPARAM, 1);
            }
            button
        };
        let ok = button("Use this size", BS_DEFPUSHBUTTON as u32, IDOK);
        let cancel = button("Cancel", BS_PUSHBUTTON as u32, IDCANCEL);

        PREVIEW.with(|preview| *preview.borrow_mut() = Some(Preview { owner, font, big_font, ok, cancel }));
        WINDOW.with(|window| *window.borrow_mut() = hwnd);

        EnableWindow(owner, 0);
        layout(hwnd);
        ShowWindow(hwnd, SW_SHOW);
        SetForegroundWindow(hwnd);
    }
}

/// The normal and the large text font, created for `dpi`.
fn create_fonts(dpi: i32) -> (HFONT, HFONT) {
    unsafe {
        let mut metrics: NONCLIENTMETRICSW = zeroed();
        metrics.cbSize = size_of::<NONCLIENTMETRICSW>() as u32;
        if SystemParametersInfoForDpi(
            SPI_GETNONCLIENTMETRICS,
            metrics.cbSize,
            &mut metrics as *mut NONCLIENTMETRICSW as *mut _,
            0,
            dpi as u32,
        ) == 0
        {
            return (null_mut(), null_mut());
        }

        let normal = CreateFontIndirectW(&metrics.lfMessageFont);
        let mut large = metrics.lfMessageFont;
        large.lfHeight = large.lfHeight * 5 / 2;
        large.lfWeight = 600;
        (normal, CreateFontIndirectW(&large))
    }
}

/// The white card in the middle that holds the size and the buttons.
fn card_rect(client: &RECT, dpi: i32) -> RECT {
    let s = |value: i32| value * dpi / 96;
    let (client_w, client_h) = (client.right - client.left, client.bottom - client.top);
    let width = s(300).min(client_w - s(16)).max(0);
    let height = s(150).min(client_h - s(16)).max(0);
    let left = client.left + (client_w - width) / 2;
    let top = client.top + (client_h - height) / 2;
    RECT { left, top, right: left + width, bottom: top + height }
}

fn layout(hwnd: HWND) {
    let Some((_, _, _, ok, cancel)) = state() else { return };
    unsafe {
        let mut client: RECT = zeroed();
        GetClientRect(hwnd, &mut client);
        let dpi = dpi_of(hwnd);
        let s = |value: i32| value * dpi / 96;

        let card = card_rect(&client, dpi);
        let (button_h, ok_w, cancel_w, gap) = (s(30), s(116), s(84), s(10));
        let total = ok_w + gap + cancel_w;
        let x = card.left + ((card.right - card.left) - total) / 2;
        let y = card.bottom - s(14) - button_h;
        MoveWindow(ok, x, y, ok_w, button_h, 1);
        MoveWindow(cancel, x + ok_w + gap, y, cancel_w, button_h, 1);
        InvalidateRect(hwnd, null(), 0);
    }
}

fn fill(hdc: HDC, rect: &RECT, color: u32) {
    unsafe {
        let brush = CreateSolidBrush(color);
        FillRect(hdc, rect, brush);
        DeleteObject(brush as HGDIOBJ);
    }
}

fn rounded(hdc: HDC, rect: &RECT, radius: i32, fill_color: u32, border: Option<u32>) {
    if rect.right <= rect.left || rect.bottom <= rect.top {
        return;
    }
    unsafe {
        let brush = CreateSolidBrush(fill_color);
        let pen = match border {
            Some(color) => CreatePen(PS_SOLID, 1, color),
            None => GetStockObject(NULL_PEN) as _,
        };
        let old_brush = SelectObject(hdc, brush as HGDIOBJ);
        let old_pen = SelectObject(hdc, pen as HGDIOBJ);
        RoundRect(hdc, rect.left, rect.top, rect.right, rect.bottom, radius * 2, radius * 2);
        SelectObject(hdc, old_pen);
        SelectObject(hdc, old_brush);
        DeleteObject(brush as HGDIOBJ);
        if border.is_some() {
            DeleteObject(pen as HGDIOBJ);
        }
    }
}

/// Size of the window in pixels at 100% scaling, which is the unit the
/// settings use.
fn current_size(hwnd: HWND) -> (u32, u32) {
    unsafe {
        let mut rect: RECT = zeroed();
        GetWindowRect(hwnd, &mut rect);
        let dpi = i64::from(dpi_of(hwnd));
        let to_units = |pixels: i32| {
            let value = (i64::from(pixels) * 96 + dpi / 2) / dpi;
            (value.max(0) as u32).clamp(1, MAX_SIZE)
        };
        (to_units(rect.right - rect.left), to_units(rect.bottom - rect.top))
    }
}

/// Draws a simple chat-window mock-up with the size card on top.
fn draw(hdc: HDC, hwnd: HWND, client: &RECT) {
    let dpi = dpi_of(hwnd);
    let s = |value: i32| value * dpi / 96;
    let (client_w, client_h) = (client.right, client.bottom);

    fill(hdc, client, rgb(255, 255, 255));

    // Sidebar with a few chat-list bars.
    let side_w = s(220).min(client_w * 24 / 100);
    fill(hdc, &RECT { left: 0, top: 0, right: side_w, bottom: client_h }, rgb(247, 247, 248));
    if side_w > s(60) {
        for row in 0..5 {
            let top = s(24 + row * 30);
            rounded(
                hdc,
                &RECT { left: s(14), top, right: side_w - s(14), bottom: top + s(14) },
                s(7),
                rgb(230, 230, 233),
                None,
            );
        }
    }

    // A message from you, a few lines of an answer, and the input box.
    let content_w = client_w - side_w;
    let bubble_w = (content_w / 2).min(s(240));
    rounded(
        hdc,
        &RECT { left: client_w - s(24) - bubble_w, top: s(28), right: client_w - s(24), bottom: s(28) + s(34) },
        s(17),
        rgb(236, 236, 238),
        None,
    );
    for (row, share) in [80, 65, 45].into_iter().enumerate() {
        let top = s(86) + row as i32 * s(20);
        let width = (content_w - s(48)) * share / 100;
        rounded(
            hdc,
            &RECT { left: side_w + s(24), top, right: side_w + s(24) + width, bottom: top + s(10) },
            s(5),
            rgb(226, 226, 229),
            None,
        );
    }
    let input_h = s(44);
    rounded(
        hdc,
        &RECT {
            left: side_w + s(24),
            top: client_h - s(20) - input_h,
            right: client_w - s(24),
            bottom: client_h - s(20),
        },
        s(22),
        rgb(240, 240, 242),
        None,
    );

    // The card with the live size.
    let card = card_rect(client, dpi);
    rounded(hdc, &card, s(14), rgb(255, 255, 255), Some(rgb(205, 205, 210)));

    let Some((_, font, big_font, _, _)) = state() else { return };
    unsafe {
        SetBkMode(hdc, TRANSPARENT as i32);

        let (width, height) = current_size(hwnd);
        let mut readout = RECT { left: card.left, top: card.top + s(12), right: card.right, bottom: card.top + s(50) };
        let size_text = wide(&format!("{width} x {height}"));
        let old_font = SelectObject(hdc, big_font as HGDIOBJ);
        SetTextColor(hdc, rgb(30, 30, 30));
        DrawTextW(hdc, size_text.as_ptr(), -1, &mut readout, DT_CENTER | DT_VCENTER | DT_SINGLELINE);

        let mut hint = RECT {
            left: card.left + s(14),
            top: card.top + s(54),
            right: card.right - s(14),
            bottom: card.top + s(98),
        };
        let hint_text = wide("Drag the edges or corners of this window to the size you want.");
        SelectObject(hdc, font as HGDIOBJ);
        SetTextColor(hdc, rgb(95, 95, 100));
        DrawTextW(hdc, hint_text.as_ptr(), -1, &mut hint, DT_CENTER | DT_WORDBREAK);
        SelectObject(hdc, old_font);
    }
}

fn paint(hwnd: HWND) {
    unsafe {
        let mut ps: PAINTSTRUCT = zeroed();
        let hdc = BeginPaint(hwnd, &mut ps);
        let mut client: RECT = zeroed();
        GetClientRect(hwnd, &mut client);

        // Draw off-screen first so resizing does not flicker.
        let memory = CreateCompatibleDC(hdc);
        let bitmap = CreateCompatibleBitmap(hdc, client.right.max(1), client.bottom.max(1));
        let old_bitmap = SelectObject(memory, bitmap as HGDIOBJ);
        draw(memory, hwnd, &client);
        BitBlt(hdc, 0, 0, client.right, client.bottom, memory, 0, 0, SRCCOPY);
        SelectObject(memory, old_bitmap);
        DeleteObject(bitmap as HGDIOBJ);
        DeleteDC(memory);

        EndPaint(hwnd, &ps);
    }
}

/// Closes the sample window and gives control back to Settings.
fn close(hwnd: HWND) {
    if let Some((owner, ..)) = state() {
        unsafe {
            EnableWindow(owner, 1);
        }
    }
    unsafe {
        DestroyWindow(hwnd);
    }
}

fn accept(hwnd: HWND) {
    let (width, height) = current_size(hwnd);
    let (width, height) = (width.max(MIN_WIDTH), height.max(MIN_HEIGHT));
    if let Some((owner, ..)) = state() {
        crate::settings_ui::set_window_size(owner, width, height);
    }
    close(hwnd);
}

unsafe extern "system" fn window_proc(hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match message {
        WM_COMMAND => {
            match (wparam & 0xFFFF) as i32 {
                IDOK => accept(hwnd),
                IDCANCEL => close(hwnd),
                _ => {}
            }
            0
        }
        WM_GETMINMAXINFO => {
            let info = unsafe { &mut *(lparam as *mut MINMAXINFO) };
            let dpi = dpi_of(hwnd);
            info.ptMinTrackSize = POINT { x: MIN_WIDTH as i32 * dpi / 96, y: MIN_HEIGHT as i32 * dpi / 96 };
            0
        }
        WM_SIZE => {
            layout(hwnd);
            0
        }
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            paint(hwnd);
            0
        }
        WM_CLOSE => {
            close(hwnd);
            0
        }
        WM_DESTROY => {
            let taken = PREVIEW.with(|preview| preview.try_borrow_mut().ok().and_then(|mut preview| preview.take()));
            WINDOW.with(|window| *window.borrow_mut() = null_mut());
            if let Some(preview) = taken {
                unsafe {
                    EnableWindow(preview.owner, 1);
                    for font in [preview.font, preview.big_font] {
                        if !font.is_null() {
                            DeleteObject(font as HGDIOBJ);
                        }
                    }
                }
            }
            0
        }
        _ => unsafe { DefWindowProcW(hwnd, message, wparam, lparam) },
    }
}
