#[test]
fn phases_smoke_logs_the_phase_tree() {
    let out = super::run("phases", None);
    let err = super::stderr(&out);
    assert!(out.status.success(), "{err}");
    assert!(out.stdout.is_empty(), "logs must not go to stdout");
    assert!(!err.contains("phase missing"), "{err}");
    let mut spans = Vec::new();
    let mut device_ns = Vec::new();
    let mut window_ns = Vec::new();
    for line in err.lines() {
        if let Some((_, rest)) = line.split_once("device_ns ") {
            let token = rest
                .split_whitespace()
                .next()
                .unwrap_or_else(|| panic!("{line}"));
            device_ns.push(token.parse::<u64>().unwrap_or_else(|_| panic!("{line}")));
            continue;
        }
        if let Some((_, rest)) = line.split_once("window_ns ") {
            let token = rest
                .split_whitespace()
                .next()
                .unwrap_or_else(|| panic!("{line}"));
            window_ns.push(token.parse::<u64>().unwrap_or_else(|_| panic!("{line}")));
            continue;
        }
        let Some((_, rest)) = line.split_once("phase ") else {
            continue;
        };
        let mut parts = rest.split_whitespace();
        let name = parts.next().unwrap_or_else(|| panic!("{line}")).to_string();
        let depth: u8 = parts
            .next()
            .unwrap_or_else(|| panic!("{line}"))
            .parse()
            .unwrap_or_else(|_| panic!("{line}"));
        let start: u64 = parts
            .next()
            .unwrap_or_else(|| panic!("{line}"))
            .parse()
            .unwrap_or_else(|_| panic!("{line}"));
        let end: u64 = parts
            .next()
            .unwrap_or_else(|| panic!("{line}"))
            .parse()
            .unwrap_or_else(|_| panic!("{line}"));
        assert!(start <= end, "{line}");
        match name.as_str() {
            "frame" | "tick" | "frame.events" => assert_eq!(depth, 0, "{line}"),
            "tick.pre" | "input.latch" | "frame.update" | "frame.diag" | "render.encode" => {
                assert_eq!(depth, 1, "{line}");
            }
            "parkour.tick" => assert_eq!(depth, 2, "{line}"),
            other => panic!("unexpected phase {other}\n{err}"),
        }
        spans.push(Span {
            name,
            depth,
            start,
            end,
        });
    }
    let mut names: Vec<_> = spans.iter().map(|span| span.name.as_str()).collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(
        names,
        [
            "frame",
            "frame.diag",
            "frame.events",
            "frame.update",
            "input.latch",
            "parkour.tick",
            "render.encode",
            "tick",
            "tick.pre",
        ],
        "{err}"
    );
    let parents = parents_of(&spans);
    assert!(
        (0..spans.len()).any(|index| {
            let children = child_names(&spans, &parents, index);
            spans[index].name == "frame"
                && children.contains(&"frame.update")
                && children.contains(&"frame.diag")
        }),
        "aim frame lost frame.update\n{err}"
    );
    for (index, span) in spans.iter().enumerate() {
        let children = child_names(&spans, &parents, index);
        if span.name == "frame" && children.contains(&"render.encode") {
            assert!(
                children.contains(&"frame.diag"),
                "paint frame lost frame.diag\n{err}"
            );
        }
        let parent = parents[index].map(|parent| spans[parent].name.as_str());
        match span.name.as_str() {
            "parkour.tick" => assert_eq!(parent, Some("tick.pre"), "{err}"),
            "tick.pre" | "input.latch" => assert_eq!(parent, Some("tick"), "{err}"),
            "frame.update" | "frame.diag" | "render.encode" => {
                assert_eq!(parent, Some("frame"), "{err}");
            }
            "frame" | "tick" | "frame.events" => assert_eq!(parent, None, "{err}"),
            other => panic!("unexpected phase {other}\n{err}"),
        }
    }
    assert!(!device_ns.is_empty(), "no device motion\n{err}");
    for ns in &device_ns {
        assert!(
            spans.iter().any(|span| {
                span.name == "frame.events" && span.start <= *ns && *ns <= span.end
            }),
            "device motion fell outside frame.events\n{err}"
        );
    }
    assert!(!window_ns.is_empty(), "no window event\n{err}");
    for ns in &window_ns {
        assert!(
            spans.iter().any(|span| {
                span.name == "frame.events"
                    && span.start <= *ns
                    && *ns <= span.end
                    && device_ns
                        .iter()
                        .all(|stamp| *stamp < span.start || *stamp > span.end)
            }),
            "window event fell outside its frame.events\n{err}"
        );
    }
}

struct Span {
    name: String,
    depth: u8,
    start: u64,
    end: u64,
}

fn parents_of(spans: &[Span]) -> Vec<Option<usize>> {
    spans
        .iter()
        .enumerate()
        .map(|(index, span)| parent_of(spans, index, span.depth))
        .collect()
}

fn parent_of(spans: &[Span], index: usize, depth: u8) -> Option<usize> {
    if depth == 0 {
        return None;
    }
    let want = depth - 1;
    for (later, span) in spans.iter().enumerate().skip(index + 1) {
        if span.depth < want {
            break;
        }
        if span.depth == want {
            return Some(later);
        }
    }
    panic!("{} closed without a parent", spans[index].name);
}

fn child_names<'a>(spans: &'a [Span], parents: &[Option<usize>], parent: usize) -> Vec<&'a str> {
    spans
        .iter()
        .enumerate()
        .filter(|(index, _)| parents[*index] == Some(parent))
        .map(|(_, span)| span.name.as_str())
        .collect()
}
