#![cfg(windows)]
//! Exercise real WebView2 startup through the installer's three process modes.
use anyhow::{Result, ensure};
use std::{
    fs,
    path::Path,
    process::{Child, Command},
    ptr::null_mut,
    thread,
    time::{Duration, Instant},
};
use windows_sys::Win32::{Foundation::HWND, UI::WindowsAndMessaging::*};

struct Setup(HWND);
impl Drop for Setup {
    fn drop(&mut self) {
        // SAFETY: the test thread owns this hidden setup window.
        unsafe {
            DestroyWindow(self.0);
        }
    }
}

struct Process(Child);
impl Drop for Process {
    fn drop(&mut self) {
        if matches!(self.0.try_wait(), Ok(None)) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
}

fn start(mode: &str, setup: &Setup, local: &Path) -> Result<Process> {
    Ok(Process(
        Command::new(env!("CARGO_BIN_EXE_spacelibre-termius"))
            .arg(mode)
            .arg((setup.0 as isize).to_string())
            .env("LOCALAPPDATA", local)
            .env("SPACELIBRE_DISABLE_UPDATES", "1")
            .spawn()?,
    ))
}

fn exits(mut process: Process) -> Result<()> {
    let start = Instant::now();
    loop {
        if let Some(status) = process.0.try_wait()? {
            ensure!(status.success(), "Desktop process exited with {status}");
            return Ok(());
        }
        ensure!(start.elapsed() < Duration::from_secs(30), "Process timeout");
        thread::sleep(Duration::from_millis(10));
    }
}

fn desktop(pid: u32) -> HWND {
    // SAFETY: enumerate only windows owned by this test's child PID. No
    // user window is activated or sent a message by title alone.
    unsafe {
        let mut window = null_mut();
        loop {
            window = FindWindowExW(null_mut(), window, std::ptr::null(), std::ptr::null());
            if window.is_null() {
                return window;
            }
            let mut owner = 0;
            GetWindowThreadProcessId(window, &mut owner);
            if owner == pid && !view(window).is_null() {
                return window;
            }
        }
    }
}

fn view(window: HWND) -> HWND {
    // SAFETY: only queries the window hierarchy for a fixed class name.
    unsafe {
        FindWindowExW(
            window,
            null_mut(),
            windows_sys::w!("WRY_WEBVIEW"),
            std::ptr::null(),
        )
    }
}

#[test]
#[ignore = "requires the Windows WebView2 runtime"]
fn installer_reuses_the_hidden_renderer_only_on_run() -> Result<()> {
    let local = tempfile::tempdir()?;
    let root = local.path().join("spacelibre/terminal");
    // SAFETY: a system STATIC control with no owner or application callbacks.
    let setup = Setup(unsafe {
        CreateWindowExW(
            0,
            windows_sys::w!("STATIC"),
            std::ptr::null(),
            0,
            0,
            0,
            1,
            1,
            null_mut(),
            null_mut(),
            null_mut(),
            std::ptr::null(),
        )
    });
    ensure!(!setup.0.is_null(), "Cannot create simulated setup window");
    let mut warm = start("--prepare-install", &setup, local.path())?;
    let started = Instant::now();
    let window = loop {
        let window = desktop(warm.0.id());
        if !window.is_null() {
            break window;
        }
        ensure!(
            warm.0.try_wait()?.is_none() && started.elapsed().as_secs() < 30,
            "No preloaded WebView"
        );
        thread::sleep(Duration::from_millis(10));
    };
    exits(start("--wait-install", &setup, local.path())?)?;
    // SAFETY: this is the test child's top-level window.
    assert_eq!(unsafe { IsWindowVisible(window) }, 0);
    assert!(!root.join("window.lock").exists());
    assert!(!root.join("vault.bin").exists());
    let begin = Instant::now();
    exits(start("--finish-install", &setup, local.path())?)?;
    // SAFETY: query the same handles until the WebView is shown, then
    // close only the test child after verifying its identity again.
    unsafe {
        while IsWindowVisible(view(window)) == 0 {
            ensure!(
                warm.0.try_wait()?.is_none() && begin.elapsed().as_secs() < 15,
                "Warm desktop failed to activate"
            );
            thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(desktop(warm.0.id()), window);
        assert!(root.join("window.lock").exists());
        eprintln!("Run to visible WebView2: {:?}", begin.elapsed());
        PostMessageW(window, WM_CLOSE, 0, 0);
    }
    // Explorer may not be available on a hosted worker. In that case
    // closing must still let the desktop exit normally.
    if unsafe { !GetShellWindow().is_null() } {
        wait_for(|| unsafe { IsWindowVisible(window) == 0 })?;
        let child_view = view(window);
        ensure!(
            warm.0.try_wait()?.is_none(),
            "Closing the idle desktop lost the warm process"
        );
        for _ in 0..3 {
            let start = Instant::now();
            let shortcut = invoke(local.path(), &[])?;
            wait_for(|| unsafe {
                IsWindowVisible(window) != 0 && IsWindowVisible(child_view) != 0
            })?;
            eprintln!("Shortcut to warm workspace: {:?}", start.elapsed());
            exits(shortcut)?;
            assert_eq!(desktop(warm.0.id()), window);
            assert_eq!(view(window), child_view);
            // SAFETY: close only the verified test-owned window.
            unsafe {
                PostMessageW(window, WM_CLOSE, 0, 0);
            }
            wait_for(|| unsafe { IsWindowVisible(window) == 0 })?;
        }
        exits(invoke(local.path(), &["--quit"])?)?;
    }
    exits(warm)
}

fn wait_for(mut done: impl FnMut() -> bool) -> Result<()> {
    let start = Instant::now();
    while !done() {
        ensure!(start.elapsed().as_secs() < 20, "Window state timeout");
        thread::sleep(Duration::from_millis(4));
    }
    Ok(())
}

fn invoke(local: &Path, args: &[&str]) -> Result<Process> {
    Ok(Process(
        Command::new(env!("CARGO_BIN_EXE_spacelibre-termius"))
            .args(args)
            .env("LOCALAPPDATA", local)
            .env_remove("SPACELIBRE_EXIT_ON_CLOSE")
            .env("SPACELIBRE_DISABLE_UPDATES", "1")
            .spawn()?,
    ))
}

#[test]
#[ignore = "requires the Windows WebView2 runtime"]
fn background_launch_prepares_only_the_renderer_until_open() -> Result<()> {
    let local = tempfile::tempdir()?;
    let other = tempfile::tempdir()?;
    let mut warm = invoke(local.path(), &["--background"])?;
    let pid = warm.0.id();
    wait_for(|| !desktop(pid).is_null())?;
    let window = desktop(pid);
    let root = local.path().join("spacelibre/terminal");
    // Wait for the renderer's IPC handshake. A WRY_WEBVIEW host alone
    // does not mean the page has finished loading.
    wait_for(|| unsafe {
        !GetPropW(window, windows_sys::w!("spacelibre.SSH.prepared")).is_null()
    })?;
    // A corrupt vault would terminate a normal launch. Preparation must
    // leave it entirely alone, including when invoked twice.
    fs::write(root.join("vault.bin"), b"invalid")?;
    exits(invoke(local.path(), &["--background"])?)?;
    exits(invoke(other.path(), &["--quit"])?)?;
    assert!(warm.0.try_wait()?.is_none());
    assert_eq!(unsafe { IsWindowVisible(window) }, 0);
    fs::remove_file(root.join("vault.bin"))?;
    let start = Instant::now();
    let open = invoke(local.path(), &[])?;
    wait_for(|| unsafe { IsWindowVisible(view(window)) != 0 })?;
    eprintln!("Open prepared workspace: {:?}", start.elapsed());
    exits(open)?;
    assert_eq!(desktop(pid), window);
    fs::write(root.join("exit-on-close"), b"")?;
    // SAFETY: this is still the test-owned window.
    unsafe {
        PostMessageW(window, WM_CLOSE, 0, 0);
    }
    exits(warm)
}
