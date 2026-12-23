#[test]
fn debug_overlay_clears_each_frame_and_counts_the_cpu_drop() {
    let out = super::run("debug", None);
    let err = super::stderr(&out);
    assert!(out.status.success(), "{err}");
    assert!(out.stdout.is_empty(), "logs must not go to stdout");
    let line = err
        .lines()
        .find(|line| line.contains("debug_overlay "))
        .unwrap_or_else(|| panic!("debug_overlay missing in {err}"));
    let drops: u32 = line
        .split_whitespace()
        .next_back()
        .unwrap_or_else(|| panic!("{line}"))
        .parse()
        .unwrap_or_else(|_| panic!("{line}"));
    assert_eq!(drops, 1, "{err}");
}
