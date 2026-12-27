//! Per-profile Windows tray. All window and menu operations stay on the
//! owning Tao thread. Second invocations pass only a fixed activation code.
use super::{Message, Proxy, launcher};
use anyhow::{Result, ensure};
use sha2::{Digest, Sha256};
use spacelibre_termius::i18n::{current, tr};
use std::{
    cell::RefCell,
    env, fs,
    os::windows::ffi::OsStrExt,
    path::{Path, PathBuf},
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM},
    UI::{Shell::*, WindowsAndMessaging::*},
};
use winreg::{RegKey, enums::*};

const TRAY: u32 = WM_APP + 0x565;
const OPEN: u32 = TRAY + 1;
const QUIT: u32 = TRAY + 2;
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const APP: &str = "spacelibre SSH";

#[derive(Clone, Copy)]
pub enum Action {
    Open,
    Quit,
    Menu,
    RestoreIcon,
}

thread_local! {
    static EVENTS: RefCell<Option<Proxy>> = const { RefCell::new(None) };
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

fn profile() -> Option<Vec<u16>> {
    let path = env::var_os("LOCALAPPDATA")?;
    let mut id = Sha256::new();
    for unit in path.encode_wide() {
        id.update(unit.to_le_bytes());
    }
    Some(wide(&format!(
        "spacelibre.SSH.window.{}",
        super::updates::hex(&id.finalize())
    )))
}

// The single-window file lock remains authoritative. This is just a shortcut
// to a window that already acquired it. Never relay probes or update handoffs.
pub fn existing(background: bool, quit: bool) -> bool {
    let Some(key) = profile() else { return false };
    // SAFETY: only query top-level windows on this desktop. No process
    // pointers, filenames or commands cross the window-message boundary.
    unsafe {
        let mut hwnd = null_mut();
        loop {
            hwnd = FindWindowExW(null_mut(), hwnd, null(), null());
            if hwnd.is_null() {
                return false;
            }
            if GetPropW(hwnd, key.as_ptr()).is_null() {
                continue;
            }
            if background {
                return true;
            }
            let mut pid = 0;
            GetWindowThreadProcessId(hwnd, &mut pid);
            if pid != 0 && !quit {
                AllowSetForegroundWindow(pid);
            }
            if quit {
                use windows_sys::Win32::{
                    Foundation::{CloseHandle, WAIT_OBJECT_0},
                    System::Threading::{OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject},
                };
                // The uninstaller must never delete a running executable or
                // force-close a session if the owner cancels the prompt.
                let process = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
                if process.is_null() {
                    std::process::exit(2);
                }
                let closed = PostMessageW(hwnd, QUIT, 0, 0) != 0
                    && WaitForSingleObject(process, 5000) == WAIT_OBJECT_0;
                CloseHandle(process);
                if !closed {
                    std::process::exit(2);
                }
                return true;
            }
            return PostMessageW(hwnd, OPEN, 0, 0) != 0;
        }
    }
}

unsafe extern "system" fn procedure(
    hwnd: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
    _: usize,
    taskbar: usize,
) -> LRESULT {
    // Windows may destroy the native window before Tao drops its callback.
    if msg == WM_NCDESTROY {
        let icon = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: 1,
            ..Default::default()
        };
        unsafe {
            Shell_NotifyIconW(NIM_DELETE, &icon);
        }
    }
    let action = match msg {
        OPEN => Some(Action::Open),
        QUIT => Some(Action::Quit),
        TRAY => match l as u32 {
            WM_LBUTTONUP | WM_LBUTTONDBLCLK => Some(Action::Open),
            WM_RBUTTONUP | WM_CONTEXTMENU => Some(Action::Menu),
            _ => None,
        },
        _ if taskbar != 0 && msg as usize == taskbar => Some(Action::RestoreIcon),
        _ => None,
    };
    if let Some(action) = action {
        EVENTS.with_borrow(|slot| {
            if let Some(proxy) = slot {
                let _ = proxy.send_event(Message::Tray(action));
            }
        });
        return 0;
    }
    // SAFETY: preserve Tao's window procedure for all unrelated messages.
    unsafe { DefSubclassProc(hwnd, msg, w, l) }
}

pub struct Tray {
    hwnd: HWND,
    key: Vec<u16>,
    exit_on_close: PathBuf,
    pub hidden: bool,
    available: bool,
}

impl Tray {
    pub fn attach(hwnd: isize, root: &Path, proxy: &Proxy, hidden: bool) -> Option<Self> {
        let hwnd = hwnd as HWND;
        let key = profile()?;
        // SAFETY: hwnd is the desktop's live native window on this thread.
        // Subclass data is a message number, never a borrowed Rust pointer.
        unsafe {
            let taskbar = RegisterWindowMessageW(windows_sys::w!("TaskbarCreated"));
            if SetWindowSubclass(hwnd, Some(procedure), 1, taskbar as usize) == 0 {
                return None;
            }
            if SetPropW(hwnd, key.as_ptr(), std::ptr::dangling_mut()) == 0 {
                RemoveWindowSubclass(hwnd, Some(procedure), 1);
                return None;
            }
        }
        EVENTS.with_borrow_mut(|slot| *slot = Some(proxy.clone()));
        Some(Self {
            hwnd,
            key,
            exit_on_close: root.join("exit-on-close"),
            hidden,
            available: false,
        })
    }

    fn icon(&self, op: u32) -> bool {
        // SAFETY: borrow the actual application icon for this synchronous
        // shell call. Ownership stays with the Tao window.
        unsafe {
            let icon = SendMessageW(self.hwnd, WM_GETICON, ICON_SMALL as usize, 0);
            let mut data = NOTIFYICONDATAW {
                cbSize: size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: self.hwnd,
                uID: 1,
                uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
                uCallbackMessage: TRAY,
                hIcon: icon as _,
                ..Default::default()
            };
            for (dst, src) in data.szTip.iter_mut().zip(APP.encode_utf16()) {
                *dst = src;
            }
            Shell_NotifyIconW(op, &data) != 0
        }
    }

    pub fn prepared(&mut self) {
        // Report the actual local renderer handshake, not the earlier
        // creation of the WebView2 host window.
        unsafe {
            SetPropW(
                self.hwnd,
                windows_sys::w!("spacelibre.SSH.prepared"),
                std::ptr::dangling_mut(),
            );
        }
        if !self.available {
            self.restore_icon();
        }
    }

    pub fn restore_icon(&mut self) {
        self.available = self.icon(NIM_ADD) || self.icon(NIM_MODIFY);
    }

    pub fn can_hide(&self) -> bool {
        self.available && !self.hidden && matches!(self.exit_on_close.try_exists(), Ok(false))
    }

    pub fn show(&mut self, window: &tao::window::Window) {
        self.hidden = false;
        window.set_visible(true);
        window.set_minimized(false);
        window.set_focus();
        // SAFETY: this window is owned by the current thread.
        unsafe {
            SetForegroundWindow(self.hwnd);
        }
    }

    pub fn menu(&self) -> Result<Option<Action>> {
        let keep = !self.exit_on_close.try_exists()?;
        let command = launcher::installed()
            .ok()
            .map(|exe| format!("\"{}\" --background", exe.display()));
        let login = command
            .as_ref()
            .is_some_and(|cmd| login_command().as_ref() == Some(cmd));
        // SAFETY: Windows copies each terminated string into a temporary menu.
        // TrackPopupMenu returns only a static command ID.
        let item = unsafe {
            let menu = CreatePopupMenu();
            ensure!(!menu.is_null(), tr("Failed"));
            let checked = |v| if v { MF_CHECKED } else { MF_UNCHECKED };
            AppendMenuW(menu, MF_STRING, 1, wide(tr("Open")).as_ptr());
            AppendMenuW(
                menu,
                MF_STRING | checked(keep),
                2,
                wide(tr("Keep running in the system tray")).as_ptr(),
            );
            if command.is_some() {
                AppendMenuW(
                    menu,
                    MF_STRING | checked(login),
                    3,
                    wide(tr("Start in the background at Windows sign-in")).as_ptr(),
                );
            }
            AppendMenuW(menu, MF_SEPARATOR, 0, null());
            AppendMenuW(menu, MF_STRING, 4, wide(tr("Quit spacelibre SSH")).as_ptr());
            let mut pos = POINT::default();
            GetCursorPos(&mut pos);
            SetForegroundWindow(self.hwnd);
            let layout = if matches!(current(), "ar" | "he" | "fa") {
                TPM_LAYOUTRTL
            } else {
                0
            };
            let item = TrackPopupMenu(
                menu,
                TPM_RETURNCMD | TPM_RIGHTBUTTON | layout,
                pos.x,
                pos.y,
                0,
                self.hwnd,
                null(),
            );
            DestroyMenu(menu);
            PostMessageW(self.hwnd, WM_NULL, 0, 0);
            item
        };
        match item {
            1 => return Ok(Some(Action::Open)),
            2 if keep => {
                fs::File::create_new(&self.exit_on_close)?;
            }
            2 => fs::remove_file(&self.exit_on_close)?,
            3 if let Some(cmd) = command => {
                let (key, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(RUN)?;
                if login {
                    if login_command().as_ref() == Some(&cmd) {
                        key.delete_value(APP)?;
                    }
                } else {
                    ensure!(login_command().is_none(), tr("Failed"));
                    key.set_value(APP, &cmd)?;
                }
            }
            4 => return Ok(Some(Action::Quit)),
            _ => {}
        }
        Ok(None)
    }
}

fn login_command() -> Option<String> {
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(RUN)
        .ok()?
        .get_value(APP)
        .ok()
}

impl Drop for Tray {
    fn drop(&mut self) {
        self.icon(NIM_DELETE);
        EVENTS.with_borrow_mut(|slot| *slot = None);
        // SAFETY: remove only our own property and subclass.
        unsafe {
            RemovePropW(self.hwnd, self.key.as_ptr());
            RemovePropW(self.hwnd, windows_sys::w!("spacelibre.SSH.prepared"));
            RemoveWindowSubclass(self.hwnd, Some(procedure), 1);
        }
    }
}
