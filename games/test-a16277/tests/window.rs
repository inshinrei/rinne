use std::io::Read;
use std::process::{Child, Command, Output, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, Instant};

fn scratch(name: &str) -> std::path::PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "rinne-r010-window-{name}-{n}-{}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

fn run(smoke: &str, config_body: Option<&str>) -> Output {
    run_until(smoke, config_body, |_| {})
}

fn run_until(smoke: &str, config_body: Option<&str>, on_ready: impl FnOnce(u32)) -> Output {
    let mut on_ready = Some(on_ready);
    let dir = scratch(smoke);
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_test-a16277"));
    cmd.env_remove("RUST_LOG");
    cmd.env("RINNE_SMOKE", smoke);
    cmd.env("RINNE_CONFIG", dir.join("rinne.ron"));
    cmd.stdout(Stdio::piped());
    cmd.stderr(Stdio::piped());
    if let Some(body) = config_body {
        std::fs::write(dir.join("rinne.ron"), body).expect("write config");
    }
    let mut child = Reap(Some(cmd.spawn().expect("run test-a16277")));
    let stdout = child
        .0
        .as_mut()
        .expect("child")
        .stdout
        .take()
        .expect("stdout");
    let stderr = child
        .0
        .as_mut()
        .expect("child")
        .stderr
        .take()
        .expect("stderr");
    let seen = Arc::new(AtomicBool::new(false));
    let seen_reader = Arc::clone(&seen);
    let stdout_thread = thread::spawn(move || read_all(stdout));
    let stderr_thread = thread::spawn(move || read_until(stderr, b"physical_size", &seen_reader));
    let started = Instant::now();
    let status = loop {
        if seen.load(Ordering::Relaxed)
            && let Some(close) = on_ready.take()
        {
            close(child.0.as_ref().expect("child").id());
        }
        match child.0.as_mut().expect("child").try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if started.elapsed() > Duration::from_secs(20) => {
                let status = child.finish();
                let err =
                    String::from_utf8_lossy(&stderr_thread.join().expect("stderr")).into_owned();
                let _ = stdout_thread.join();
                panic!("timed out ({status}):\n{err}");
            }
            Ok(None) => thread::sleep(Duration::from_millis(20)),
            Err(err) => panic!("wait: {err}"),
        }
    };
    child.0 = None;
    Output {
        status,
        stdout: stdout_thread.join().expect("stdout"),
        stderr: stderr_thread.join().expect("stderr"),
    }
}

struct Reap(Option<Child>);

impl Reap {
    fn finish(&mut self) -> std::process::ExitStatus {
        let mut child = self.0.take().expect("child");
        let _ = child.kill();
        child.wait().expect("wait for killed test game")
    }
}

impl Drop for Reap {
    fn drop(&mut self) {
        if let Some(mut child) = self.0.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

fn read_all(mut pipe: impl Read) -> Vec<u8> {
    let mut buf = Vec::new();
    let _ = pipe.read_to_end(&mut buf);
    buf
}

fn read_until(mut pipe: impl Read, marker: &[u8], seen: &AtomicBool) -> Vec<u8> {
    let mut buf = Vec::new();
    let mut tmp = [0; 256];
    loop {
        match pipe.read(&mut tmp) {
            Ok(0) | Err(_) => break,
            Ok(n) => {
                buf.extend_from_slice(&tmp[..n]);
                if !seen.load(Ordering::Relaxed)
                    && buf.windows(marker.len()).any(|window| window == marker)
                {
                    seen.store(true, Ordering::Relaxed);
                }
            }
        }
    }
    buf
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

fn shutdowns(err: &str) -> usize {
    err.lines()
        .filter(|line| line.contains("test_a16277: shutdown"))
        .count()
}

fn finite_after(err: &str, marker: &str) -> f64 {
    let Some((_, rest)) = err.split_once(marker) else {
        panic!("{err}");
    };
    let Some(token) = rest.split_whitespace().next() else {
        panic!("{err}");
    };
    token
        .parse()
        .unwrap_or_else(|_| panic!("{token} is not a number in {err}"))
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
fn request_platform_close(pid: u32, title: &str) {
    let deadline = Instant::now() + Duration::from_secs(3);
    let mut last = String::new();
    while Instant::now() < deadline {
        match platform_close(pid, title, deadline) {
            Ok(()) => return,
            Err(err) => last = err,
        }
        thread::sleep(Duration::from_millis(50));
    }
    panic!("could not close window {title} of pid {pid}: {last}");
}

#[cfg(target_os = "macos")]
fn platform_close(pid: u32, _title: &str, deadline: Instant) -> Result<(), String> {
    let script = r#"on run argv
  set targetPid to (item 1 of argv) as integer
  tell application "System Events"
    tell (first process whose unix id is targetPid)
      click (first button of window 1 whose subrole is "AXCloseButton")
    end tell
  end tell
end run"#;
    let mut child = Command::new("osascript")
        .arg("-")
        .arg(pid.to_string())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|err| err.to_string())?;
    use std::io::Write;
    child
        .stdin
        .take()
        .expect("osascript stdin")
        .write_all(script.as_bytes())
        .map_err(|err| err.to_string())?;
    let out = wait_until(child, deadline)?;
    if out.status.success() {
        Ok(())
    } else {
        Err(format!(
            "{}{}",
            String::from_utf8_lossy(&out.stderr),
            String::from_utf8_lossy(&out.stdout)
        ))
    }
}

#[cfg(target_os = "macos")]
fn wait_until(mut child: Child, deadline: Instant) -> Result<Output, String> {
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                let mut stdout = Vec::new();
                let mut stderr = Vec::new();
                if let Some(pipe) = child.stdout.as_mut() {
                    pipe.read_to_end(&mut stdout)
                        .map_err(|err| err.to_string())?;
                }
                if let Some(pipe) = child.stderr.as_mut() {
                    pipe.read_to_end(&mut stderr)
                        .map_err(|err| err.to_string())?;
                }
                return Ok(Output {
                    status,
                    stdout,
                    stderr,
                });
            }
            Ok(None) if Instant::now() >= deadline => {
                let _ = child.kill();
                let _ = child.wait();
                return Err("osascript timed out".to_string());
            }
            Ok(None) => thread::sleep(Duration::from_millis(20)),
            Err(err) => return Err(err.to_string()),
        }
    }
}

#[cfg(target_os = "linux")]
fn platform_close(_pid: u32, title: &str, _deadline: Instant) -> Result<(), String> {
    wm_delete::send(title)
}

#[test]
fn close_logs_scale_and_size() {
    let out = run("1", None);
    let err = stderr(&out);
    assert!(out.status.success(), "{err}");
    assert!(out.stdout.is_empty(), "logs must not go to stdout");
    assert!(err.contains("scale_factor "), "{err}");
    assert!(finite_after(&err, "scale_factor ").is_finite(), "{err}");
    assert!(err.contains("physical_size "), "{err}");
    assert_eq!(shutdowns(&err), 1, "{err}");
    assert!(!err.contains("out of memory"), "{err}");
}

#[test]
fn resize_reaches_800_by_600() {
    let out = run(
        "resize",
        Some("(version: 1, window: (size: (1280, 720), vsync: true,))"),
    );
    let err = stderr(&out);
    assert!(out.status.success(), "{err}");
    assert!(out.stdout.is_empty(), "logs must not go to stdout");
    assert!(err.contains("resized 800x600"), "{err}");
    assert!(
        err.lines().any(|line| line.ends_with("drawn 800x600")),
        "{err}"
    );
    assert!(
        err.lines().any(|line| line.ends_with("present_mode Fifo")),
        "{err}"
    );
    assert!(
        err.lines().any(|line| line.ends_with("gpu_creations 0")),
        "{err}"
    );
}

#[test]
fn resize_without_vsync_reports_auto_no_vsync() {
    let out = run(
        "resize",
        Some("(version: 1, window: (size: (1280, 720), vsync: false,))"),
    );
    let err = stderr(&out);
    assert!(out.status.success(), "{err}");
    assert!(out.stdout.is_empty(), "logs must not go to stdout");
    assert!(err.contains("resized 800x600"), "{err}");
    assert!(
        err.lines().any(|line| line.ends_with("drawn 800x600")),
        "{err}"
    );
    assert!(
        err.lines()
            .any(|line| line.ends_with("present_mode AutoNoVsync")),
        "{err}"
    );
    assert!(
        err.lines().any(|line| line.ends_with("gpu_creations 0")),
        "{err}"
    );
}

#[test]
fn surface_second_draw_creates_nothing_and_zero_size_keeps_config() {
    let out = run("surface", None);
    let err = stderr(&out);
    assert!(out.status.success(), "{err}");
    assert!(out.stdout.is_empty(), "logs must not go to stdout: {err}");
    assert!(
        err.lines().any(|line| line.ends_with("frame_creations 0")),
        "{err}"
    );
    assert!(
        err.lines()
            .any(|line| line.ends_with("same_size_creations 0")),
        "{err}"
    );
    assert!(
        err.lines()
            .any(|line| line.ends_with("new_size_creations 2")),
        "{err}"
    );
    let before = size_after(&err, "configured_before");
    let after = size_after(&err, "configured_after");
    assert_eq!(before, after, "{err}");
    assert!(before.0 > 0 && before.1 > 0, "{err}");
}

#[cfg(feature = "alloc-count")]
#[test]
fn alloc_frames_charge_wgpu_not_ours() {
    let out = run("alloc", None);
    let err = stderr(&out);
    assert!(out.status.success(), "{err}");
    assert!(out.stdout.is_empty(), "logs must not go to stdout: {err}");
    assert!(
        err.lines().any(|line| line.ends_with("ours_allocs 0")),
        "{err}"
    );
    let line = err
        .lines()
        .find(|line| line.contains("wgpu_allocs "))
        .unwrap_or_else(|| panic!("wgpu_allocs missing in {err}"));
    let count: u64 = line
        .split_whitespace()
        .next_back()
        .unwrap_or_else(|| panic!("{line}"))
        .parse()
        .unwrap_or_else(|_| panic!("{line}"));
    assert!(count > 0 && count <= 150, "{err}");
}

fn size_after(err: &str, marker: &str) -> (u32, u32) {
    let line = err
        .lines()
        .find(|line| line.contains(marker))
        .unwrap_or_else(|| panic!("{marker} missing in {err}"));
    let token = line
        .split_whitespace()
        .next_back()
        .unwrap_or_else(|| panic!("{line}"));
    let (w, h) = token
        .split_once('x')
        .unwrap_or_else(|| panic!("{token} in {err}"));
    (
        w.parse().unwrap_or_else(|_| panic!("{token} in {err}")),
        h.parse().unwrap_or_else(|_| panic!("{token} in {err}")),
    )
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
#[test]
fn window_manager_close_runs_shutdown_once() {
    let title = format!("rinne-close-{}-{}", std::process::id(), line!());
    let body = format!("(version: 1, window: (title: {title:?}, size: (800, 600)),)");
    let out = run_until("stay", Some(&body), |pid| {
        request_platform_close(pid, &title)
    });
    let err = stderr(&out);
    assert!(out.status.success(), "{err}");
    assert_eq!(shutdowns(&err), 1, "{err}");
}

#[test]
fn zero_frame_arena_exits_instead_of_panicking() {
    let out = run("1", Some("(version: 1, budgets: (frame_arena_kib: 0,))"));
    let err = stderr(&out);
    assert_eq!(out.status.code(), Some(1), "{err}");
    assert!(err.contains(": frame_arena_kib: 0 out of range"), "{err}");
    assert!(!err.contains("panicked"), "{err}");
    assert!(!err.contains("out of memory"), "{err}");
}

/// Sends `WM_DELETE_WINDOW` to every X window with this title.
///
/// `xdotool windowclose` destroys the window, and `wmctrl -c` needs a window
/// manager. winit turns this client message into `CloseRequested`.
#[cfg(target_os = "linux")]
mod wm_delete {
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
}
