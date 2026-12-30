use std::ffi::{c_char, c_int, c_void, CStr};
use std::os::unix::ffi::OsStrExt;
use std::sync::atomic::{AtomicU32, Ordering};
extern "C" {
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
    fn __errno_location() -> *mut c_int;
}
static MATCHES: AtomicU32 = AtomicU32::new(0);
#[no_mangle]
pub unsafe extern "C" fn rename(from: *const c_char, to: *const c_char) -> c_int {
    let matches = std::env::var_os("FAIL_RENAME_TO").is_some_and(|file| file.as_bytes() == CStr::from_ptr(to).to_bytes());
    if matches && MATCHES.fetch_add(1, Ordering::SeqCst) == 3 {
        eprintln!("fixture: one EIO at selection rename number 4");
        *__errno_location() = 5;
        return -1;
    }
    type Rename = unsafe extern "C" fn(*const c_char, *const c_char) -> c_int;
    let next: Rename = std::mem::transmute(dlsym(-1isize as *mut c_void, c"rename".as_ptr()));
    next(from, to)
}
