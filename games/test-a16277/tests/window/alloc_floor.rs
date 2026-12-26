pub(super) fn frame_samples_stay_quiet(err: &str) {
    for marker in ["frame_allocs_ours", "frame_allocs_ui", "frame_allocs_audio"] {
        let line = err
            .lines()
            .find(|line| line.contains(marker))
            .unwrap_or_else(|| panic!("{marker} missing in {err}"));
        assert!(line.ends_with(" 0"), "{line}");
    }
    // AppKit resetCursorRects can mark one macOS sample. Any other spike fails.
    let cap = if cfg!(target_os = "macos") { 1 } else { 0 };
    for marker in ["frame_spikes_ours", "frame_spikes_ui", "frame_spikes_audio"] {
        let line = err
            .lines()
            .find(|line| line.contains(marker))
            .unwrap_or_else(|| panic!("{marker} missing in {err}"));
        let count: u64 = line
            .split_whitespace()
            .next_back()
            .unwrap_or_else(|| panic!("{line}"))
            .parse()
            .unwrap_or_else(|_| panic!("{line}"));
        assert!(count <= cap, "{line}");
    }
}
