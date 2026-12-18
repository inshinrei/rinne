use std::ffi::{CStr, CString, c_char, c_int, c_long, c_uint, c_ulong, c_void};
use std::mem::{align_of, size_of};

#[link(name = "dl")]
unsafe extern "C" {
    fn dlopen(filename: *const c_char, flags: c_int) -> *mut c_void;
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
    fn dlerror() -> *mut c_char;
}

// LP64 libX11 `XClientMessageEvent`. winit treats data[0] == WM_DELETE_WINDOW as close.
#[repr(C)]
#[derive(Clone, Copy)]
struct XClientMessageEvent {
    type_: c_int,
    serial: c_ulong,
    send_event: c_int,
    display: *mut c_void,
    window: c_ulong,
    message_type: c_ulong,
    format: c_int,
    data: [c_long; 5],
}

#[repr(C)]
#[derive(Clone, Copy)]
union XEvent {
    client_message: XClientMessageEvent,
    pad: [c_long; 24],
}

const _: () = {
    assert!(size_of::<XClientMessageEvent>() == 96);
    assert!(std::mem::offset_of!(XClientMessageEvent, window) == 32);
    assert!(std::mem::offset_of!(XClientMessageEvent, message_type) == 40);
    assert!(std::mem::offset_of!(XClientMessageEvent, format) == 48);
    assert!(std::mem::offset_of!(XClientMessageEvent, data) == 56);
    assert!(size_of::<XEvent>() == 192);
};

type ErrorHandler = unsafe extern "C" fn(*mut c_void, *mut c_void) -> c_int;

struct LibX11 {
    display: *mut c_void,
    close_display: unsafe extern "C" fn(*mut c_void) -> c_int,
    default_root: unsafe extern "C" fn(*mut c_void) -> c_ulong,
    intern_atom: unsafe extern "C" fn(*mut c_void, *const c_char, c_int) -> c_ulong,
    fetch_name: unsafe extern "C" fn(*mut c_void, c_ulong, *mut *mut c_char) -> c_int,
    free: unsafe extern "C" fn(*mut c_void) -> c_int,
    query_tree: unsafe extern "C" fn(
        *mut c_void,
        c_ulong,
        *mut c_ulong,
        *mut c_ulong,
        *mut *mut c_ulong,
        *mut c_uint,
    ) -> c_int,
    send_event: unsafe extern "C" fn(*mut c_void, c_ulong, c_int, c_long, *mut XEvent) -> c_int,
    flush: unsafe extern "C" fn(*mut c_void) -> c_int,
}

impl Drop for LibX11 {
    fn drop(&mut self) {
        let display = self.display;
        self.display = std::ptr::null_mut();
        if !display.is_null() {
            unsafe { (self.close_display)(display) };
        }
    }
}

impl LibX11 {
    fn open() -> Result<Self, String> {
        let lib_name = CString::new("libX11.so.6").expect("soname");
        let lib = unsafe { dlopen(lib_name.as_ptr(), 1) };
        if lib.is_null() {
            return Err(dl_last_error());
        }
        let open_display: unsafe extern "C" fn(*const c_char) -> *mut c_void =
            fn_ptr(lib, c"XOpenDisplay")?;
        let display = unsafe { open_display(std::ptr::null()) };
        if display.is_null() {
            return Err("XOpenDisplay failed".to_string());
        }
        let set_handler: unsafe extern "C" fn(ErrorHandler) -> ErrorHandler =
            fn_ptr(lib, c"XSetErrorHandler")?;
        unsafe { set_handler(ignore_error) };
        Ok(Self {
            display,
            close_display: fn_ptr(lib, c"XCloseDisplay")?,
            default_root: fn_ptr(lib, c"XDefaultRootWindow")?,
            intern_atom: fn_ptr(lib, c"XInternAtom")?,
            fetch_name: fn_ptr(lib, c"XFetchName")?,
            free: fn_ptr(lib, c"XFree")?,
            query_tree: fn_ptr(lib, c"XQueryTree")?,
            send_event: fn_ptr(lib, c"XSendEvent")?,
            flush: fn_ptr(lib, c"XFlush")?,
        })
    }

    fn windows_named(&self, title: &str) -> Result<Vec<c_ulong>, String> {
        let wanted = CString::new(title).map_err(|err| err.to_string())?;
        let root = unsafe { (self.default_root)(self.display) };
        if root == 0 {
            return Err("no root window".to_string());
        }
        let mut found = Vec::new();
        let mut stack = vec![root];
        while let Some(window) = stack.pop() {
            if self.name_is(window, &wanted)? {
                found.push(window);
            }
            stack.extend(self.children(window)?);
        }
        Ok(found)
    }

    fn name_is(&self, window: c_ulong, wanted: &CStr) -> Result<bool, String> {
        let mut raw: *mut c_char = std::ptr::null_mut();
        let status = unsafe { (self.fetch_name)(self.display, window, &mut raw) };
        if status == 0 || raw.is_null() {
            return Ok(false);
        }
        let matches = unsafe { CStr::from_ptr(raw) } == wanted;
        unsafe { (self.free)(raw.cast()) };
        Ok(matches)
    }

    fn children(&self, window: c_ulong) -> Result<Vec<c_ulong>, String> {
        let mut root = 0;
        let mut parent = 0;
        let mut kids: *mut c_ulong = std::ptr::null_mut();
        let mut count: c_uint = 0;
        let status = unsafe {
            (self.query_tree)(
                self.display,
                window,
                &mut root,
                &mut parent,
                &mut kids,
                &mut count,
            )
        };
        if status == 0 {
            return Err("XQueryTree failed".to_string());
        }
        let list = if kids.is_null() || count == 0 {
            Vec::new()
        } else {
            unsafe { std::slice::from_raw_parts(kids, count as usize).to_vec() }
        };
        if !kids.is_null() {
            unsafe { (self.free)(kids.cast()) };
        }
        Ok(list)
    }

    fn send_delete(&self, window: c_ulong) -> Result<(), String> {
        let protocols = self.atom(c"WM_PROTOCOLS")?;
        let delete = self.atom(c"WM_DELETE_WINDOW")?;
        let mut event = XEvent { pad: [0; 24] };
        event.client_message = XClientMessageEvent {
            type_: 33,
            serial: 0,
            send_event: 1,
            display: self.display,
            window,
            message_type: protocols,
            format: 32,
            data: [delete as c_long, 0, 0, 0, 0],
        };
        let status = unsafe { (self.send_event)(self.display, window, 0, 0, &mut event) };
        if status == 0 {
            return Err("XSendEvent failed".to_string());
        }
        unsafe { (self.flush)(self.display) };
        Ok(())
    }

    fn atom(&self, name: &CStr) -> Result<c_ulong, String> {
        let atom = unsafe { (self.intern_atom)(self.display, name.as_ptr(), 0) };
        if atom == 0 {
            Err(format!("XInternAtom {}", name.to_string_lossy()))
        } else {
            Ok(atom)
        }
    }
}

unsafe extern "C" fn ignore_error(_display: *mut c_void, _error: *mut c_void) -> c_int {
    0
}

pub(super) fn send(title: &str) -> Result<(), String> {
    let x = LibX11::open()?;
    let windows = x.windows_named(title)?;
    if windows.is_empty() {
        return Err(format!("no window named {title}"));
    }
    for window in windows {
        x.send_delete(window)?;
    }
    Ok(())
}

fn fn_ptr<T>(lib: *mut c_void, name: &CStr) -> Result<T, String> {
    assert_eq!(size_of::<T>(), size_of::<*mut c_void>());
    assert_eq!(align_of::<T>(), align_of::<*mut c_void>());
    let sym = unsafe { dlsym(lib, name.as_ptr()) };
    if sym.is_null() {
        return Err(format!("{}: {}", name.to_string_lossy(), dl_last_error()));
    }
    Ok(unsafe { std::ptr::read((&raw const sym).cast()) })
}

fn dl_last_error() -> String {
    let ptr = unsafe { dlerror() };
    if ptr.is_null() {
        return "unknown dynamic linker error".to_string();
    }
    unsafe { CStr::from_ptr(ptr) }
        .to_string_lossy()
        .into_owned()
}
