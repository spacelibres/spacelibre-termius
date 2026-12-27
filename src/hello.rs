//! Local application gate. DPAPI remains the at-rest protection.
use anyhow::{Result, ensure};
use spacelibre_termius::i18n::tr;
#[cfg(windows)]
use windows::{
    Security::Credentials::UI::{UserConsentVerificationResult, UserConsentVerifier},
    Win32::{Foundation::HWND, System::WinRT::IUserConsentVerifierInterop},
    core::{HSTRING, factory},
};
#[cfg(windows)]
use windows_future::IAsyncOperation;

#[cfg(windows)]
pub fn begin(hwnd: isize) -> Result<IAsyncOperation<UserConsentVerificationResult>> {
    let interop = factory::<UserConsentVerifier, IUserConsentVerifierInterop>()?;
    // Called on the UI thread with the live top-level window owned by Tao.
    Ok(unsafe {
        interop.RequestVerificationForWindowAsync(
            HWND(hwnd as *mut _),
            &HSTRING::from(tr("Verify your identity to access spacelibre SSH.")),
        )?
    })
}
#[cfg(windows)]
pub fn finish(operation: IAsyncOperation<UserConsentVerificationResult>) -> Result<()> {
    let outcome = operation.join()?;
    ensure!(
        outcome == UserConsentVerificationResult::Verified,
        tr(
            "Windows Hello verification failed. Check your PIN or biometric settings and try again."
        )
    );
    Ok(())
}

#[derive(Default)]
pub struct Gate {
    pub locked: bool,
    pub busy: bool,
    enabled: bool,
    verified: bool,
}
impl Gate {
    pub fn open(enabled: bool) -> Self {
        Self {
            enabled,
            ..Default::default()
        }
    }
    pub fn startup(enabled: bool) -> Self {
        Self {
            locked: enabled,
            ..Self::open(enabled)
        }
    }
    #[cfg(any(windows, test))]
    pub fn complete(&mut self, unlock: bool, ok: bool) {
        self.busy = false;
        if unlock && ok {
            self.locked = false
        }
        self.verified = !unlock && ok;
    }
    pub fn check_change(&self, enabled: bool) -> Result<bool> {
        let changed = enabled != self.enabled;
        ensure!(
            !self.locked && (!changed || self.verified),
            tr("Verify your identity to change the app lock.")
        );
        Ok(changed)
    }
    #[cfg(windows)]
    pub fn enabled(&self) -> bool {
        self.enabled
    }
    pub fn lock(&mut self) -> Result<()> {
        ensure!(
            self.enabled && !self.busy,
            tr("Enable Windows Hello first.")
        );
        self.verified = false;
        self.locked = true;
        Ok(())
    }
}

#[test]
fn gate_requires_verification_on_each_change() {
    let mut gate = Gate::startup(true);
    gate.complete(true, false);
    assert!(gate.locked);
    gate.complete(true, true);
    assert!(!gate.locked);
    assert!(gate.check_change(false).is_err());
    gate.complete(false, true);
    assert!(gate.check_change(false).unwrap());
    gate.lock().unwrap();
    assert!(gate.locked);
    assert!(gate.check_change(false).is_err());
    assert!(Gate::startup(false).lock().is_err());
}
