// Windows clipboard ownership is thread-affine. Never hold a clipboard open over SSH.
use crate::screen_state::{MAX_TEXT, valid_text};
use std::ptr::{null, null_mut};
use windows_sys::{
    Win32::{
        Foundation::{GlobalFree, HWND},
        System::{DataExchange::*, Memory::*},
        UI::WindowsAndMessaging::*,
    },
    core::w,
};

const TEXT: u32 = 13; // CF_UNICODETEXT
struct Open(HWND);
impl Open {
    fn acquire() -> Option<Self> {
        unsafe {
            let window = CreateWindowExW(
                0,
                w!("STATIC"),
                null(),
                0,
                0,
                0,
                0,
                0,
                HWND_MESSAGE,
                null_mut(),
                null_mut(),
                null(),
            );
            if window.is_null() {
                return None;
            }
            if OpenClipboard(window) == 0 {
                DestroyWindow(window);
                return None;
            }
            Some(Self(window))
        }
    }
}
impl Drop for Open {
    fn drop(&mut self) {
        unsafe {
            CloseClipboard();
            DestroyWindow(self.0);
        }
    }
}
pub fn version() -> Option<u64> {
    let n = unsafe { GetClipboardSequenceNumber() };
    (n != 0).then_some(n as u64)
}

pub fn read(expected: u64) -> Option<Vec<u8>> {
    let _open = Open::acquire()?;
    unsafe {
        if version() != Some(expected)
            || IsClipboardFormatAvailable(TEXT) == 0
            || IsClipboardFormatAvailable(15) != 0
        {
            return None;
        }
        for label in [
            w!("ExcludeClipboardContentFromMonitorProcessing"),
            w!("CanIncludeInClipboardHistory"),
            w!("CanUploadToCloudClipboard"),
            w!("Clipboard Viewer Ignore"),
            w!("KeePassXC"),
        ] {
            let id = RegisterClipboardFormatW(label);
            if id == 0 || IsClipboardFormatAvailable(id) != 0 {
                return None;
            }
        }
        let h = GetClipboardData(TEXT);
        if h.is_null() {
            return None;
        }
        let count = GlobalSize(h) / 2;
        if count == 0 || count > MAX_TEXT + 16 {
            return None;
        }
        let raw = GlobalLock(h) as *const u16;
        if raw.is_null() {
            return None;
        }
        let slice = std::slice::from_raw_parts(raw, count);
        let text = slice
            .iter()
            .position(|c| *c == 0)
            .and_then(|n| String::from_utf16(&slice[..n]).ok());
        GlobalUnlock(h);
        let bytes = text?.into_bytes();
        (valid_text(&bytes) && version() == Some(expected)).then_some(bytes)
    }
}

pub fn write(bytes: &[u8], expected: u64) -> bool {
    if !valid_text(bytes) {
        return false;
    }
    let units: Vec<u16> = std::str::from_utf8(bytes)
        .unwrap()
        .encode_utf16()
        .chain([0])
        .collect();
    let Some(_open) = Open::acquire() else {
        return false;
    };
    if version() != Some(expected) {
        return false;
    }
    unsafe {
        let h = GlobalAlloc(GMEM_MOVEABLE, units.len() * 2);
        if h.is_null() {
            return false;
        }
        let ptr = GlobalLock(h) as *mut u16;
        if ptr.is_null() {
            GlobalFree(h);
            return false;
        }
        std::ptr::copy_nonoverlapping(units.as_ptr(), ptr, units.len());
        GlobalUnlock(h);
        if EmptyClipboard() == 0 || SetClipboardData(TEXT, h).is_null() {
            GlobalFree(h);
            return false;
        }
        true // Windows owns h now.
    }
}
