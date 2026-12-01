//! Windows Hello (PIN, fingerprint, face) through `UserConsentVerifier`, asked over one of Peeka's windows. Windows
//! draws the dialog and checks the answer; Peeka only learns yes or no. Blocking: call it off the UI thread.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Consent {
    Ok,
    /// Cancelled, too many tries, or the dialog failed.
    Denied,
    /// Windows Hello is not set up (or is turned off by policy) on this PC.
    Unavailable,
}

#[cfg(windows)]
pub fn verify(hwnd: isize, message: &str) -> Consent {
    use windows::Security::Credentials::UI::{UserConsentVerificationResult as R, UserConsentVerifier, UserConsentVerifierAvailability as A};
    use windows::Win32::Foundation::HWND;
    use windows::Win32::System::WinRT::IUserConsentVerifierInterop;

    match UserConsentVerifier::CheckAvailabilityAsync().and_then(|op| op.join()) {
        Ok(A::Available | A::DeviceBusy) => {}
        Ok(_) => return Consent::Unavailable,
        Err(_) => return Consent::Denied,
    }
    let ask = || -> windows::core::Result<R> {
        let interop = windows::core::factory::<UserConsentVerifier, IUserConsentVerifierInterop>()?;
        // SAFETY: a window handle of this process and a valid HSTRING; the returned operation is checked.
        let op: windows_future::IAsyncOperation<R> = unsafe { interop.RequestVerificationForWindowAsync(HWND(hwnd as *mut _), &message.into())? };
        op.join()
    };
    match ask() {
        Ok(R::Verified) => Consent::Ok,
        _ => Consent::Denied,
    }
}

#[cfg(not(windows))]
pub fn verify(_hwnd: isize, _message: &str) -> Consent {
    Consent::Unavailable
}
