use std::path::{Path, PathBuf};
use std::time::SystemTime;

use glam::{Vec2, Vec3};
#[cfg(feature = "dev")]
use notify::Watcher;

#[derive(Clone, Debug)]
pub struct MeshData {
    pub positions: Vec<Vec3>,
    pub normals: Vec<Vec3>,
    pub uvs: Vec<Vec2>,
    pub indices: Vec<u32>,
}

#[derive(Debug)]
pub enum Reloaded {
    Ron(PathBuf),
}

/// Watches one level file. Mtime is checked on every poll. Feature `dev` also
/// accepts a create, remove, rename, or data event for this file, including a
/// write that keeps the same mtime. Access, metadata, and other files are ignored.
pub struct LevelWatch {
    path: PathBuf,
    seen: Option<SystemTime>,
    warned: bool,
    pending: bool,
    out: Vec<Reloaded>,
    #[cfg(feature = "dev")]
    notify: Option<NotifyWatch>,
}

#[cfg(feature = "dev")]
struct NotifyWatch {
    rx: std::sync::mpsc::Receiver<Result<notify::Event, notify::Error>>,
    /// Dropping the watcher stops its thread.
    #[allow(dead_code)]
    watcher: notify::RecommendedWatcher,
}

impl LevelWatch {
    pub fn open(path: &Path) -> Self {
        Self {
            seen: file_mtime(path),
            warned: false,
            pending: false,
            path: path.to_path_buf(),
            out: Vec::with_capacity(1),
            #[cfg(feature = "dev")]
            notify: start_notify(path),
        }
    }

    /// One changed mtime yields one [`Reloaded::Ron`]. An unchanged poll allocates nothing.
    pub fn poll_reload(&mut self) -> &[Reloaded] {
        self.drain_notify();
        let Some(mtime) = file_mtime(&self.path) else {
            if !self.warned {
                tracing::warn!("level file mtime unavailable");
                self.warned = true;
            }
            return &[];
        };
        self.warned = false;
        if self.seen == Some(mtime) && !self.pending {
            return &[];
        }
        self.pending = false;
        self.seen = Some(mtime);
        if self.out.is_empty() {
            self.out.push(Reloaded::Ron(self.path.clone()));
        }
        &self.out
    }

    #[cfg(feature = "dev")]
    fn drain_notify(&mut self) {
        let LevelWatch {
            path,
            notify,
            pending,
            ..
        } = self;
        let Some(notify) = notify.as_mut() else {
            return;
        };
        let mut hit = false;
        loop {
            match notify.rx.try_recv() {
                Ok(Ok(event))
                    if event_changes_file(event.kind)
                        && event
                            .paths
                            .iter()
                            .any(|event_path| path_is_watched(path, event_path)) =>
                {
                    hit = true;
                }
                Ok(_) => {}
                Err(_) => break,
            }
        }
        if hit {
            *pending = true;
        }
    }

    #[cfg(not(feature = "dev"))]
    fn drain_notify(&mut self) {}
}

fn file_mtime(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).ok()?.modified().ok()
}

#[cfg(feature = "dev")]
fn start_notify(path: &Path) -> Option<NotifyWatch> {
    let (tx, rx) = std::sync::mpsc::channel();
    let mut watcher = match notify::recommended_watcher(tx) {
        Ok(watcher) => watcher,
        Err(err) => {
            tracing::warn!("{err}");
            return None;
        }
    };
    if let Err(err) = watcher.watch(parent_dir(path), notify::RecursiveMode::NonRecursive) {
        tracing::warn!("{err}");
        return None;
    }
    Some(NotifyWatch { rx, watcher })
}

#[cfg(feature = "dev")]
fn event_changes_file(kind: notify::EventKind) -> bool {
    !matches!(
        kind,
        notify::EventKind::Access(_)
            | notify::EventKind::Modify(notify::event::ModifyKind::Metadata(_))
    )
}

/// The watched file, including the destination of a rename onto that name.
/// An empty parent is `.`. Parents are canonicalized only when the strings
/// differ, so an empty poll does not allocate.
#[cfg(feature = "dev")]
fn path_is_watched(level: &Path, event_path: &Path) -> bool {
    if level.file_name().is_none() || event_path.file_name() != level.file_name() {
        return false;
    }
    let want = parent_dir(level);
    let got = parent_dir(event_path);
    if want == got {
        return true;
    }
    match (std::fs::canonicalize(want), std::fs::canonicalize(got)) {
        (Ok(want), Ok(got)) => want == got,
        _ => false,
    }
}

#[cfg(feature = "dev")]
fn parent_dir(path: &Path) -> &Path {
    match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => Path::new("."),
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicU64, Ordering};

    use super::LevelWatch;
    use crate::assets::Reloaded;
    use crate::diag::NoAllocGuard;

    fn scratch(name: &str) -> PathBuf {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir =
            std::env::temp_dir().join(format!("rinne-r041-{name}-{n}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir.join("level.ron")
    }

    fn write_new(path: &Path, body: &str) {
        let before = std::fs::metadata(path)
            .and_then(|meta| meta.modified())
            .ok();
        std::fs::write(path, body).unwrap();
        let after = std::fs::metadata(path).unwrap().modified().unwrap();
        if before == Some(after) {
            std::thread::sleep(std::time::Duration::from_millis(20));
            std::fs::write(path, body).unwrap();
        }
    }

    fn ron_path(watch: &mut LevelWatch) -> PathBuf {
        let reloaded = watch.poll_reload();
        let [Reloaded::Ron(path)] = reloaded else {
            panic!("expected one ron reload, got {}", reloaded.len());
        };
        path.clone()
    }

    #[test]
    fn an_unchanged_poll_allocates_nothing() {
        let path = scratch("quiet");
        std::fs::write(&path, "v1\n").unwrap();
        let mut watch = LevelWatch::open(&path);
        #[cfg(feature = "dev")]
        {
            // FSEvents can report this write's create after the watch starts.
            drain_startup(&mut watch);
        }
        assert!(watch.poll_reload().is_empty());
        let _guard = NoAllocGuard::new("memory poll");
        assert!(watch.poll_reload().is_empty());
        assert!(watch.poll_reload().is_empty());
    }

    #[test]
    fn a_rewritten_file_polls_as_one_ron() {
        let path = scratch("rewrite");
        std::fs::write(&path, "v1\n").unwrap();
        let mut watch = LevelWatch::open(&path);
        assert!(watch.poll_reload().is_empty());
        write_new(&path, "v2\n");
        assert_eq!(ron_path(&mut watch), path);
        assert!(watch.poll_reload().is_empty());
        write_new(&path, "v3\n");
        assert_eq!(ron_path(&mut watch), path);
        assert!(watch.poll_reload().is_empty());
    }

    #[test]
    fn a_missing_mtime_warns_once_until_a_later_success() {
        let _lock = warn_lock();
        let path = scratch("missing");
        let mut watch = LevelWatch::open(&path);
        let count = std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0));
        let warns = Warns(std::sync::Arc::clone(&count));
        tracing::subscriber::with_default(warns, || {
            tracing::callsite::rebuild_interest_cache();
            assert!(watch.poll_reload().is_empty());
            {
                let _guard = NoAllocGuard::new("memory poll");
                assert!(watch.poll_reload().is_empty());
            }
            assert_eq!(count.load(Ordering::SeqCst), 1);
            write_new(&path, "v1\n");
            assert_eq!(ron_path(&mut watch), path);
            std::fs::remove_file(&path).unwrap();
            assert!(watch.poll_reload().is_empty());
            assert!(watch.poll_reload().is_empty());
            assert_eq!(count.load(Ordering::SeqCst), 2);
        });
    }

    #[cfg(feature = "dev")]
    #[test]
    fn notify_sees_a_rewritten_level_within_a_second() {
        let path = scratch("notify");
        std::fs::write(&path, "v1\n").unwrap();
        let mut watch = LevelWatch::open(&path);
        assert!(watch.notify.is_some(), "dev watch did not start");
        write_new(&path, "v2\n");
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(1);
        let mut found = false;
        while std::time::Instant::now() < deadline {
            if let [Reloaded::Ron(got)] = watch.poll_reload() {
                assert_eq!(got, &path);
                found = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert!(found, "notify poll missed {}", path.display());
        assert!(watch.poll_reload().is_empty());
    }

    #[cfg(feature = "dev")]
    #[test]
    fn notify_reports_a_write_that_keeps_the_mtime() {
        let path = scratch("stamp");
        std::fs::write(&path, "v1\n").unwrap();
        let mut watch = LevelWatch::open(&path);
        let stamp = std::fs::metadata(&path).unwrap().modified().unwrap();
        std::fs::write(&path, "v2\n").unwrap();
        let file = std::fs::File::options().write(true).open(&path).unwrap();
        file.set_modified(stamp).unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(1);
        let mut found = false;
        while std::time::Instant::now() < deadline {
            if let [Reloaded::Ron(got)] = watch.poll_reload() {
                assert_eq!(got, &path);
                found = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert!(found, "same-mtime write was ignored {}", path.display());
        assert!(watch.poll_reload().is_empty());
    }

    #[cfg(feature = "dev")]
    #[test]
    fn a_read_after_a_change_does_not_reload_again() {
        let path = scratch("read");
        std::fs::write(&path, "v1\n").unwrap();
        let mut watch = LevelWatch::open(&path);
        write_new(&path, "v2\n");
        wait_for_ron(&mut watch, &path);
        settle(&mut watch);
        assert!(watch.poll_reload().is_empty());
        let _bytes = std::fs::read(&path).unwrap();
        assert_quiet(&mut watch);
    }

    #[cfg(feature = "dev")]
    #[test]
    fn a_sibling_write_does_not_reload() {
        let path = scratch("sibling");
        std::fs::write(&path, "v1\n").unwrap();
        let mut watch = LevelWatch::open(&path);
        drain_startup(&mut watch);
        assert!(watch.poll_reload().is_empty());
        let sibling = path.with_file_name("other.ron");
        std::fs::write(&sibling, "nope\n").unwrap();
        assert_quiet(&mut watch);
    }

    #[cfg(feature = "dev")]
    #[test]
    fn an_atomic_rename_reports_when_the_mtime_is_restored() {
        let path = scratch("rename");
        std::fs::write(&path, "v1\n").unwrap();
        let mut watch = LevelWatch::open(&path);
        let stamp = std::fs::metadata(&path).unwrap().modified().unwrap();
        let temp = path.with_file_name("level.ron.tmp");
        std::fs::write(&temp, "v2\n").unwrap();
        std::fs::rename(&temp, &path).unwrap();
        let file = std::fs::File::options().write(true).open(&path).unwrap();
        file.set_modified(stamp).unwrap();
        wait_for_ron(&mut watch, &path);
        assert!(watch.poll_reload().is_empty());
    }

    #[cfg(feature = "dev")]
    #[test]
    fn a_bare_name_matches_and_another_directory_does_not() {
        assert!(super::path_is_watched(
            Path::new("level.ron"),
            Path::new("./level.ron"),
        ));
        assert!(!super::path_is_watched(
            Path::new("/tmp/rinne-a/level.ron"),
            Path::new("/tmp/rinne-b/level.ron"),
        ));
    }

    #[cfg(feature = "dev")]
    #[test]
    fn a_rename_event_is_a_content_change() {
        assert!(super::event_changes_file(notify::EventKind::Modify(
            notify::event::ModifyKind::Name(notify::event::RenameMode::Both),
        )));
    }

    #[cfg(feature = "dev")]
    fn wait_for_ron(watch: &mut LevelWatch, path: &Path) {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(1);
        while std::time::Instant::now() < deadline {
            if let [Reloaded::Ron(got)] = watch.poll_reload() {
                assert_eq!(got, path);
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        panic!("reload missed {}", path.display());
    }

    #[cfg(feature = "dev")]
    fn drain_startup(watch: &mut LevelWatch) {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(1);
        let mut quiet = 0;
        while std::time::Instant::now() < deadline {
            if watch.poll_reload().is_empty() {
                quiet += 1;
                if quiet == 10 {
                    return;
                }
            } else {
                quiet = 0;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    }

    #[cfg(feature = "dev")]
    fn settle(watch: &mut LevelWatch) {
        let deadline = std::time::Instant::now() + std::time::Duration::from_millis(300);
        while std::time::Instant::now() < deadline {
            let _ = watch.poll_reload();
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    }

    #[cfg(feature = "dev")]
    fn assert_quiet(watch: &mut LevelWatch) {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(1);
        while std::time::Instant::now() < deadline {
            assert!(watch.poll_reload().is_empty());
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    }

    fn warn_lock() -> std::sync::MutexGuard<'static, ()> {
        static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
        LOCK.lock().unwrap_or_else(|err| err.into_inner())
    }

    struct Warns(std::sync::Arc<std::sync::atomic::AtomicU32>);

    impl tracing::Subscriber for Warns {
        fn enabled(&self, _: &tracing::Metadata<'_>) -> bool {
            true
        }

        fn max_level_hint(&self) -> Option<tracing::level_filters::LevelFilter> {
            Some(tracing::level_filters::LevelFilter::TRACE)
        }

        fn new_span(&self, _: &tracing::span::Attributes<'_>) -> tracing::span::Id {
            tracing::span::Id::from_u64(1)
        }

        fn record(&self, _: &tracing::span::Id, _: &tracing::span::Record<'_>) {}

        fn record_follows_from(&self, _: &tracing::span::Id, _: &tracing::span::Id) {}

        fn event(&self, event: &tracing::Event<'_>) {
            let meta = event.metadata();
            if *meta.level() == tracing::Level::WARN && meta.target() == "rinne::assets" {
                self.0.fetch_add(1, Ordering::Relaxed);
            }
        }

        fn enter(&self, _: &tracing::span::Id) {}

        fn exit(&self, _: &tracing::span::Id) {}
    }
}
