// A macOS registration lives only as long as its DNSServiceRef.
use std::{
    ffi::{c_char, c_void},
    ptr::{null, null_mut},
};

extern "C" {
    fn DNSServiceRegister(
        service: *mut *mut c_void,
        flags: u32,
        interface: u32,
        name: *const c_char,
        kind: *const c_char,
        domain: *const c_char,
        host: *const c_char,
        port: u16,
        length: u16,
        txt: *const c_void,
        callback: Option<
            unsafe extern "C" fn(
                *mut c_void,
                u32,
                i32,
                *const c_char,
                *const c_char,
                *const c_char,
                *mut c_void,
            ),
        >,
        context: *mut c_void,
    ) -> i32;
    fn DNSServiceRefDeallocate(service: *mut c_void);
}

pub(crate) struct Registration(*mut c_void);
impl Registration {
    pub(crate) fn publish(port: u16, fingerprint: &str) -> Option<Self> {
        let hex = fingerprint.replace(':', "");
        if port == 0 || hex.len() != 64 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let mut record = vec![67u8];
        record.extend_from_slice(b"fp=");
        record.extend_from_slice(hex.as_bytes());
        let mut service = null_mut();
        // Null instance name lets Bonjour use the local Computer Name and resolve collisions.
        let result = unsafe {
            DNSServiceRegister(
                &mut service,
                0,
                0,
                null(),
                c"_kvmless._udp".as_ptr(),
                null(),
                null(),
                port.to_be(),
                record.len() as u16,
                record.as_ptr().cast(),
                None,
                null_mut(),
            )
        };
        (result == 0 && !service.is_null()).then(|| Self(service))
    }
}
impl Drop for Registration {
    fn drop(&mut self) {
        unsafe { DNSServiceRefDeallocate(self.0) }
    }
}
