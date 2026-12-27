//! First paint in the real desktop window, before WebView2 is available.
//! Use the same official icon as the title bar and the Electric Orbit light roles.
use std::ptr::{null, null_mut};
use tao::{platform::windows::WindowExtWindows, window::Window};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
    Graphics::Gdi::*,
    UI::WindowsAndMessaging::*,
};

pub struct Panel(HWND);

impl Panel {
    pub fn show(window: &Window) -> Option<Self> {
        let parent = window.hwnd() as HWND;
        let class = windows_sys::w!("SpacelibreSSH.Starting");
        // The Tao window and its icon outlive this child. All window operations
        // run on their owning UI thread. No Rust object pointers cross the ABI.
        unsafe {
            let instance = GetWindowLongPtrW(parent, GWLP_HINSTANCE) as _;
            let wc = WNDCLASSW {
                hInstance: instance,
                lpfnWndProc: Some(procedure),
                lpszClassName: class,
                hCursor: LoadCursorW(null_mut(), IDC_ARROW),
                style: CS_HREDRAW | CS_VREDRAW,
                ..Default::default()
            };
            if RegisterClassW(&wc) == 0 {
                return None;
            }
            // Prevent a late WM_ERASEBKGND on the host from clearing the
            // first painted frame or any subsequent WebView child.
            let style = GetWindowLongW(parent, GWL_STYLE);
            SetWindowLongW(parent, GWL_STYLE, style | WS_CLIPCHILDREN as i32);
            let size = window.inner_size();
            let child = CreateWindowExW(
                0,
                class,
                null(),
                WS_CHILD | WS_VISIBLE,
                0,
                0,
                size.width as i32,
                size.height as i32,
                parent,
                null_mut(),
                instance,
                null(),
            );
            if child.is_null() {
                return None;
            }
            UpdateWindow(child);
            SetTimer(child, 1, 40, None);
            Some(Self(child))
        }
    }

    pub fn resize(&self, width: u32, height: u32) {
        unsafe {
            MoveWindow(self.0, 0, 0, width as i32, height as i32, 1);
        }
    }
}

impl Drop for Panel {
    fn drop(&mut self) {
        // Destroying the child also stops its window timer.
        unsafe {
            DestroyWindow(self.0);
        }
    }
}

unsafe extern "system" fn procedure(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // The timer only invalidates the bar. No retained DC, bitmap or brush.
    unsafe {
        let mut area = RECT::default();
        GetClientRect(hwnd, &mut area);
        let (x, y) = (area.right / 2, area.bottom / 2);
        let bar = RECT {
            left: x - 64,
            right: x + 64,
            top: y + 38,
            bottom: y + 41,
        };
        match msg {
            WM_TIMER => {
                InvalidateRect(hwnd, &bar, 0);
                UpdateWindow(hwnd);
                0
            }
            WM_PAINT => {
                let mut paint = PAINTSTRUCT::default();
                let dc = BeginPaint(hwnd, &mut paint);
                if !dc.is_null() {
                    let brush = GetStockObject(DC_BRUSH);
                    // COLORREF uses BGR channel order.
                    SetDCBrushColor(dc, 0xf9f5f1);
                    FillRect(dc, &area, brush);
                    let icon = SendMessageW(GetParent(hwnd), WM_GETICON, ICON_SMALL as usize, 0);
                    if icon != 0 {
                        DrawIconEx(
                            dc,
                            x - 32,
                            y - 43,
                            icon as _,
                            64,
                            64,
                            0,
                            null_mut(),
                            DI_NORMAL,
                        );
                    }
                    SetDCBrushColor(dc, 0xd8d0c9);
                    FillRect(dc, &bar, brush);
                    let offset = ((GetMessageTime() as u32 % 1600) as i32 - 800).abs() * 96 / 800;
                    let left = bar.left + offset;
                    SetDCBrushColor(dc, 0xe06c00);
                    FillRect(
                        dc,
                        &RECT {
                            left,
                            right: left + 32,
                            ..bar
                        },
                        brush,
                    );
                }
                EndPaint(hwnd, &paint);
                0
            }
            _ => DefWindowProcW(hwnd, msg, w, l),
        }
    }
}
