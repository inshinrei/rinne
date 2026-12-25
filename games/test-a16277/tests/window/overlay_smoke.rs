#[cfg(debug_assertions)]
#[test]
fn reload_smoke_clears_unsaved_through_the_loop() {
    let out = super::run_until("reload", None, None, Some("reload"), |_| {});
    let err = super::stderr(&out);
    assert!(out.status.success(), "{err}");
    assert!(out.stdout.is_empty(), "logs must not go to stdout");
    let (before, after) = err
        .split_once("tuning_hot ")
        .unwrap_or_else(|| panic!("{err}"));
    assert!(before.contains("tuning_dirty 1"), "{err}");
    let speed: f32 = after
        .split_whitespace()
        .next()
        .unwrap_or_else(|| panic!("{err}"))
        .parse()
        .unwrap_or_else(|_| panic!("{err}"));
    assert_eq!(speed, 8.0, "{err}");
    let rest = after
        .split_once("tuning_dirty ")
        .unwrap_or_else(|| panic!("{err}"))
        .1;
    assert!(rest.starts_with('0'), "{err}");
}

#[test]
fn overlay_smoke_paints_until_it_closes() {
    let out = super::run_until("overlay", None, None, Some("overlay"), |_| {});
    let err = super::stderr(&out);
    assert!(out.status.success(), "{err}");
    assert!(out.stdout.is_empty(), "logs must not go to stdout");
    assert!(
        err.lines().any(|line| line.ends_with("overlay_opened 0")),
        "{err}"
    );
    let (open, shut) = err
        .split_once("overlay_closed")
        .unwrap_or_else(|| panic!("{err}"));
    assert!(open.contains("overlay_encode"), "{err}");
    assert!(!shut.contains("overlay_encode"), "{err}");
    assert!(err.contains("overlay_done"), "{err}");
    #[cfg(debug_assertions)]
    {
        assert!(err.contains("overlay_pointer"), "{err}");
        let (armed, after_open) = err
            .split_once("overlay_opened")
            .unwrap_or_else(|| panic!("{err}"));
        assert!(
            armed.contains("cursor Locked") || armed.contains("cursor Confined"),
            "{err}"
        );
        assert!(
            after_open
                .lines()
                .any(|line| line.ends_with("overlay_click 0")),
            "{err}"
        );
        assert!(
            !after_open.contains("cursor Locked") && !after_open.contains("cursor Confined"),
            "{err}"
        );
    }
}

#[cfg(feature = "alloc-count")]
#[test]
fn alloc_frames_charge_ui_not_ours() {
    let out = super::run_until("overlay", None, None, Some("overlay"), |_| {});
    let err = super::stderr(&out);
    assert!(out.status.success(), "{err}");
    assert_eq!(logged(&err, "overlay_ours "), 0, "{err}");
    let ui = logged(&err, "overlay_ui ");
    assert!(ui > 0, "{err}");
}

#[cfg(feature = "alloc-count")]
fn logged(err: &str, marker: &str) -> u64 {
    let line = err
        .lines()
        .find(|line| line.contains(marker))
        .unwrap_or_else(|| panic!("{marker} missing in {err}"));
    line.split_whitespace()
        .next_back()
        .unwrap_or_else(|| panic!("{line}"))
        .parse()
        .unwrap_or_else(|_| panic!("{line}"))
}
