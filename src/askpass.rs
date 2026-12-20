//! OpenSSH SSH_ASKPASS helper. Credentials go back only on the helper's
//! stdout pipe. Only an encrypted blob may go through the WebView or disk.
use std::{
    io::{self, Write},
    ptr::{null, null_mut},
};
use windows_sys::Win32::{Security::Credentials::*, UI::WindowsAndMessaging::*};

pub fn prompt() -> i32 {
    let Some(question) = std::env::args().nth(1) else {
        return 1;
    };
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<_>>();
    let caption = wide("spacelibre SSH");
    let message = wide(&question);
    // Buffers and labels remain live until the native modal call returns.
    if std::env::var("SSH_ASKPASS_PROMPT").as_deref() == Ok("confirm")
        || question.contains("yes/no")
    {
        let ok = unsafe {
            MessageBoxW(
                null_mut(),
                message.as_ptr(),
                caption.as_ptr(),
                MB_YESNO | MB_DEFBUTTON2 | MB_ICONWARNING | MB_SETFOREGROUND,
            )
        };
        return if ok == IDYES && io::stdout().write_all(b"yes\n").is_ok() {
            0
        } else {
            1
        };
    }
    if let Ok(blob) = std::env::var("SPACELIBRE_CREDENTIAL")
        && !blob.is_empty()
    {
        let Ok((address, _, user, password)) = spacelibre_termius::connection::Host::unseal(&blob)
        else {
            return 1;
        };
        if !question
            .trim()
            .eq_ignore_ascii_case(&format!("{user}@{address}'s password:"))
        {
            return 1;
        }
        return i32::from(writeln!(io::stdout(), "{password}").is_err());
    }
    match secret(&question) {
        Some(value) => i32::from(writeln!(io::stdout(), "{value}").is_err()),
        None => 1,
    }
}

pub fn secret(question: &str) -> Option<String> {
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<_>>();
    let caption = wide("spacelibre SSH");
    let message = wide(question);
    let info = CREDUI_INFOW {
        cbSize: std::mem::size_of::<CREDUI_INFOW>() as u32,
        pszMessageText: message.as_ptr(),
        pszCaptionText: caption.as_ptr(),
        ..Default::default()
    };
    let mut label = [0u16; 514];
    label[..4].copy_from_slice(&wide("SSH"));
    let mut secret = [0u16; 256];
    let flags = CREDUI_FLAGS_ALWAYS_SHOW_UI
        | CREDUI_FLAGS_DO_NOT_PERSIST
        | CREDUI_FLAGS_GENERIC_CREDENTIALS
        | CREDUI_FLAGS_KEEP_USERNAME;
    let status = unsafe {
        CredUIPromptForCredentialsW(
            &info,
            caption.as_ptr(),
            null(),
            0,
            label.as_mut_ptr(),
            514,
            secret.as_mut_ptr(),
            256,
            null_mut(),
            flags,
        )
    };
    if status != 0 {
        return None;
    }
    let n = secret.iter().position(|&x| x == 0).unwrap_or(0);
    let result = String::from_utf16(&secret[..n]).ok();
    secret.fill(0);
    result
}
