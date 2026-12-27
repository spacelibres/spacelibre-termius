//! Interactive Windows setup starts the actual desktop process while unpacking.
//! Only the standard checked Run action opens the gate to user data.
use std::{
    env,
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
    ptr,
};
use windows_sys::Win32::{
    Foundation::{ERROR_ALREADY_EXISTS, GetLastError, WAIT_OBJECT_0, WAIT_TIMEOUT},
    System::Threading::{
        CreateEventW, EVENT_MODIFY_STATE, OpenEventW, SYNCHRONIZATION_SYNCHRONIZE, SetEvent,
        WaitForSingleObject,
    },
    UI::WindowsAndMessaging::IsWindow,
};

pub enum Launch {
    Normal,
    Prepare(Gate, Renderer),
    Exit,
}

pub struct Gate {
    signal: OwnedHandle,
    parent: isize,
}

// The completion page can race a cold WebView2 runtime. Setup waits for
// the first local IPC request, not for user data or an arbitrary sleep.
pub struct Renderer(OwnedHandle);

impl Renderer {
    fn open(parent: isize, create: bool) -> Option<Self> {
        let name = format!(
            "Local\\spacelibre.SSH.{}.renderer.{parent}\0",
            env!("CARGO_PKG_VERSION")
        )
        .encode_utf16()
        .collect::<Vec<_>>();
        // SAFETY: the terminated name is valid. Setup can only wait on an
        // existing renderer, never create a signal for an absent desktop.
        unsafe {
            let handle = if create {
                CreateEventW(ptr::null(), 1, 0, name.as_ptr())
            } else {
                OpenEventW(SYNCHRONIZATION_SYNCHRONIZE, 0, name.as_ptr())
            };
            (!handle.is_null()).then(|| Self(OwnedHandle::from_raw_handle(handle)))
        }
    }

    pub fn ready(&self) {
        // SAFETY: this handle is owned for the entire call.
        unsafe {
            SetEvent(self.0.as_raw_handle());
        }
    }

    fn wait(&self, limit_ms: u32) -> bool {
        // SAFETY: this handle is owned for the entire bounded wait.
        unsafe { WaitForSingleObject(self.0.as_raw_handle(), limit_ms) == WAIT_OBJECT_0 }
    }
}

fn name(parent: isize) -> Vec<u16> {
    format!(
        "Local\\spacelibre.SSH.{}.setup.{parent}\0",
        env!("CARGO_PKG_VERSION")
    )
    .encode_utf16()
    .collect()
}

fn prepare(parent: isize) -> Option<Gate> {
    let name = name(parent);
    // SAFETY: the terminated name lives across the call. A successful
    // CreateEvent returns one owned, non-inherited handle.
    unsafe {
        let handle = CreateEventW(ptr::null(), 1, 0, name.as_ptr());
        if handle.is_null() {
            return None;
        }
        let exists = GetLastError() == ERROR_ALREADY_EXISTS;
        let signal = OwnedHandle::from_raw_handle(handle);
        (!exists).then_some(Gate { signal, parent })
    }
}

fn finish(parent: isize) -> bool {
    let name = name(parent);
    // SAFETY: OpenEvent only requests permission to signal our version's
    // event. No paths, credentials or commands come from the installer.
    unsafe {
        let handle = OpenEventW(EVENT_MODIFY_STATE, 0, name.as_ptr());
        if handle.is_null() {
            return false;
        }
        let handle = OwnedHandle::from_raw_handle(handle);
        SetEvent(handle.as_raw_handle()) != 0
    }
}

pub fn launch() -> Launch {
    let mut args = env::args_os().skip(1);
    let Some(mode) = args.next() else {
        return Launch::Normal;
    };
    let parent = args
        .next()
        .and_then(|arg| arg.to_str()?.parse::<isize>().ok());
    if mode == "--prepare-install" {
        // SAFETY: IsWindow only queries an opaque HWND.
        return parent
            .filter(|id| unsafe { IsWindow(*id as _) } != 0)
            .and_then(|id| Some(Launch::Prepare(prepare(id)?, Renderer::open(id, true)?)))
            .unwrap_or(Launch::Exit);
    }
    if mode == "--wait-install" {
        if let Some(renderer) = parent.and_then(|id| Renderer::open(id, false)) {
            renderer.wait(15_000);
        }
        return Launch::Exit;
    }
    if mode == "--finish-install" && parent.is_some_and(finish) {
        return Launch::Exit;
    }
    // Setup may have finished before the warm process started or after it
    // failed. This process then becomes the normal visible desktop.
    Launch::Normal
}

impl Gate {
    pub fn wait(self) -> bool {
        // SAFETY: self owns signal for the entire wait. Keep a short grace
        // after the installer exits for its already-launched Finish process.
        unsafe {
            loop {
                match WaitForSingleObject(self.signal.as_raw_handle(), 100) {
                    WAIT_OBJECT_0 => return true,
                    WAIT_TIMEOUT if IsWindow(self.parent as _) != 0 => {}
                    WAIT_TIMEOUT => {
                        return WaitForSingleObject(self.signal.as_raw_handle(), 2000)
                            == WAIT_OBJECT_0;
                    }
                    _ => return false,
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renderer_ready_is_latched_and_never_counts_as_run() {
        let id = -(std::process::id() as isize) - 2;
        let gate = prepare(id).unwrap();
        assert!(Renderer::open(id, false).is_none());
        let renderer = Renderer::open(id, true).unwrap();
        assert!(!renderer.wait(2));
        renderer.ready();
        assert!(Renderer::open(id, false).unwrap().wait(0));
        assert!(Renderer::open(id - 1, false).is_none());
        assert_eq!(
            unsafe { WaitForSingleObject(gate.signal.as_raw_handle(), 0) },
            WAIT_TIMEOUT
        );
    }

    #[test]
    fn finish_only_releases_one_matching_setup() {
        let id = -(std::process::id() as isize);
        assert!(!finish(id));
        let gate = prepare(id).unwrap();
        assert!(prepare(id).is_none());
        assert!(!finish(id - 1));
        assert!(finish(id));
        assert!(gate.wait());
        assert!(!finish(id));
    }

    #[test]
    fn closed_setup_without_run_discards_the_preload() {
        let gate = prepare(0).unwrap();
        assert!(!gate.wait());
        assert!(!finish(0));
    }
}
