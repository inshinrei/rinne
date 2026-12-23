#[test]
fn debug_overlay_uploads_the_player_wire_and_counts_the_drop() {
    let out = super::run("debug", None);
    let err = super::stderr(&out);
    assert!(out.status.success(), "{err}");
    assert!(out.stdout.is_empty(), "logs must not go to stdout");
    assert_eq!(logged(&err, "debug_lines "), 68 + 3, "{err}");
    assert_eq!(logged(&err, "debug_overlay "), 1, "{err}");
}

fn logged(err: &str, marker: &str) -> u32 {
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
