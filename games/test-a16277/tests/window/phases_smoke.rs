#[test]
fn phases_smoke_logs_the_phase_tree() {
    let out = super::run("phases", None);
    let err = super::stderr(&out);
    assert!(out.status.success(), "{err}");
    assert!(out.stdout.is_empty(), "logs must not go to stdout");
    assert!(!err.contains("phase missing"), "{err}");
    let mut names = std::collections::BTreeSet::new();
    for line in err.lines() {
        let Some((_, rest)) = line.split_once("phase ") else {
            continue;
        };
        let mut parts = rest.split_whitespace();
        let name = parts.next().unwrap_or_else(|| panic!("{line}"));
        let depth: u8 = parts
            .next()
            .unwrap_or_else(|| panic!("{line}"))
            .parse()
            .unwrap_or_else(|_| panic!("{line}"));
        match name {
            "frame" | "tick" | "frame.events" => assert_eq!(depth, 0, "{line}"),
            "tick.pre" | "input.latch" | "frame.update" | "frame.diag" | "render.encode" => {
                assert!(depth >= 1, "{line}");
            }
            "parkour.tick" => assert!(depth >= 2, "{line}"),
            other => panic!("unexpected phase {other}\n{err}"),
        }
        names.insert(name);
    }
    let expect = [
        "frame",
        "frame.diag",
        "frame.events",
        "frame.update",
        "input.latch",
        "parkour.tick",
        "render.encode",
        "tick",
        "tick.pre",
    ];
    let got: Vec<_> = names.into_iter().collect();
    assert_eq!(got, expect, "{err}");
}
