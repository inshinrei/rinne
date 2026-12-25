#[cfg(target_os = "macos")]
pub(super) fn bytes() -> u64 {
    macos()
}

#[cfg(target_os = "linux")]
pub(super) fn bytes() -> u64 {
    linux()
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
pub(super) fn bytes() -> u64 {
    0
}

#[cfg(target_os = "macos")]
fn macos() -> u64 {
    #[repr(C, packed(4))]
    struct Basic {
        virtual_size: u64,
        resident_size: u64,
        resident_size_max: u64,
        user_seconds: i32,
        user_micros: i32,
        system_seconds: i32,
        system_micros: i32,
        policy: i32,
        suspend_count: i32,
    }
    unsafe extern "C" {
        static mach_task_self_: u32;
        fn task_info(target: u32, flavor: u32, info: *mut i32, count: *mut u32) -> i32;
    }
    let mut info = std::mem::MaybeUninit::<Basic>::uninit();
    let mut count = (std::mem::size_of::<Basic>() / std::mem::size_of::<u32>()) as u32;
    let kr = unsafe { task_info(mach_task_self_, 20, info.as_mut_ptr().cast(), &mut count) };
    if kr != 0 {
        return 0;
    }
    // `packed(4)` may leave `resident_size` short of a `u64` alignment.
    unsafe { info.as_ptr().cast::<u64>().add(1).read_unaligned() }
}

#[cfg(target_os = "linux")]
fn linux() -> u64 {
    use std::sync::atomic::{AtomicI32, AtomicU64, Ordering};
    // glibc `_SC_PAGESIZE`.
    const SC_PAGESIZE: i32 = 30;
    const O_CLOEXEC: i32 = 0x80000;
    static PAGE: AtomicU64 = AtomicU64::new(0);
    static FD: AtomicI32 = AtomicI32::new(-1);
    unsafe extern "C" {
        // These names are runtime symbols. The signatures have to match std.
        fn open(path: *const std::ffi::c_char, flags: i32, ...) -> i32;
        fn read(fd: i32, buf: *mut std::ffi::c_void, count: usize) -> isize;
        fn close(fd: i32) -> i32;
        fn lseek(fd: i32, offset: i64, whence: i32) -> i64;
        fn sysconf(name: i32) -> i64;
    }
    let page = {
        let cached = PAGE.load(Ordering::Relaxed);
        if cached != 0 {
            cached
        } else {
            let size = unsafe { sysconf(SC_PAGESIZE) };
            if size <= 0 {
                return 0;
            }
            let size = size as u64;
            PAGE.store(size, Ordering::Relaxed);
            size
        }
    };
    let fd = {
        let existing = FD.load(Ordering::Relaxed);
        if existing >= 0 {
            existing
        } else {
            let opened = unsafe { open(c"/proc/self/statm".as_ptr(), O_CLOEXEC) };
            if opened < 0 {
                return 0;
            }
            match FD.compare_exchange(-1, opened, Ordering::Relaxed, Ordering::Relaxed) {
                Ok(_) => opened,
                Err(current) => {
                    unsafe { close(opened) };
                    current
                }
            }
        }
    };
    let mut buf = [0u8; 96];
    let read_len = unsafe {
        if lseek(fd, 0, 0) < 0 {
            return 0;
        }
        read(fd, buf.as_mut_ptr().cast(), buf.len())
    };
    if read_len <= 0 {
        return 0;
    }
    let pages = match resident_pages(&buf[..read_len as usize]) {
        Some(pages) => pages,
        None => return 0,
    };
    pages.saturating_mul(page)
}

#[cfg(target_os = "linux")]
fn resident_pages(buf: &[u8]) -> Option<u64> {
    let mut index = 0;
    while index < buf.len() && buf[index] == b' ' {
        index += 1;
    }
    while index < buf.len() && buf[index] != b' ' && buf[index] != 0 {
        index += 1;
    }
    while index < buf.len() && buf[index] == b' ' {
        index += 1;
    }
    let mut value = 0u64;
    let mut any = false;
    while index < buf.len() && buf[index].is_ascii_digit() {
        any = true;
        value = value
            .saturating_mul(10)
            .saturating_add(u64::from(buf[index] - b'0'));
        index += 1;
    }
    any.then_some(value)
}
