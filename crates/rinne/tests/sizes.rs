use std::collections::BTreeMap;
use std::mem::size_of;
use std::path::{Path, PathBuf};

use rinne::mem::Handle;
use rinne::render::{DrawItem, MeshRenderer, ModelRows};
use serde::Deserialize;

const SIZES: &[(&str, u32)] = &[
    ("Entity", 8),
    ("Handle", 8),
    ("Transform", 48),
    ("PrevTransform", 48),
    ("GlobalTransform", 48),
    ("MeshRenderer", 20),
    ("Visible", 1),
    ("DrawItem", 72),
    ("GpuInstanceTransform", 48),
    ("InputFrame", 40),
    ("MovementEvent", 48),
    ("Character", 512),
    ("LocomotionPose", 224),
    ("Mode", 112),
    ("Controller", 512),
    ("CharCore", 288),
    ("Rule", 24),
    ("Momentum", 12),
    ("FeelState", 80),
    ("AnimOut", 160),
    ("Dust", 40),
    ("TrailPoint", 20),
    ("Contact", 32),
    ("SlideHit", 32),
    ("RayHit", 40),
    ("DebugLine", 32),
];

const HOT_FILES: &[&str] = &[
    "character/mod.rs",
    "character/ground.rs",
    "character/step.rs",
    "character/depen.rs",
    "character/safe.rs",
    "parkour/mod.rs",
    "physics/mod.rs",
    "physics/queries.rs",
    "physics/capsule.rs",
    "render.rs",
];

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Baseline {
    queries: BTreeMap<String, u32>,
    sizes: BTreeMap<String, u32>,
    ui_allocs: u32,
}

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read_to_string(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|err| panic!("read {}: {err}", path.display()))
}

#[test]
fn section_4_1_sizes() {
    assert_eq!(SIZES.len(), 26);
    let path = repo_root().join("perf/baseline.ron");
    let text = read_to_string(&path);
    let parsed: Baseline =
        ron::from_str(&text).unwrap_or_else(|err| panic!("parse {}: {err}", path.display()));
    assert!(parsed.queries.is_empty());
    let _ = parsed.ui_allocs;

    let expected: BTreeMap<&str, u32> = SIZES.iter().copied().collect();
    assert_eq!(expected.len(), SIZES.len(), "duplicate size name");
    let actual: BTreeMap<&str, u32> = parsed
        .sizes
        .iter()
        .map(|(name, bytes)| (name.as_str(), *bytes))
        .collect();
    assert_eq!(actual, expected);
    assert_eq!(size_of::<Handle<u32>>(), 8);
    assert_eq!(parsed.sizes.get("Handle").copied(), Some(8));
    assert_eq!(size_of::<MeshRenderer>(), 20);
    assert_eq!(parsed.sizes.get("MeshRenderer").copied(), Some(20));
    assert_eq!(size_of::<DrawItem>(), 72);
    assert_eq!(parsed.sizes.get("DrawItem").copied(), Some(72));
    assert_eq!(size_of::<ModelRows>(), 48);
    assert_eq!(parsed.sizes.get("GpuInstanceTransform").copied(), Some(48));
}

#[test]
fn hot_files_have_no_box_dyn() {
    assert!(contains_box_dyn("let x: Box<dyn Send> = todo!();"));
    assert!(contains_box_dyn("Box <\n dyn Send>"));
    assert!(contains_box_dyn("Box</*c*/dyn Send>"));
    assert!(contains_box_dyn("Box</*\nc\n*/dyn Send>"));
    assert!(contains_box_dyn("Box<//c\ndyn Send>"));
    assert!(!contains_box_dyn("Box</*dyn*/>"));
    assert!(!contains_box_dyn("Box<dyno>"));
    assert!(!contains_box_dyn("Boxed<dyn Send>"));
    assert!(!contains_box_dyn("let boxed = 1;"));

    let src = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src");
    for name in HOT_FILES {
        let path = src.join(name);
        let text = read_to_string(&path);
        assert!(!contains_box_dyn(&text), "{name} matches Box<dyn");
    }
}

fn contains_box_dyn(src: &str) -> bool {
    let bytes = src.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if box_at(bytes, i) && dyn_after_box(bytes, i + 3) {
            return true;
        }
        i += 1;
    }
    false
}

fn box_at(bytes: &[u8], i: usize) -> bool {
    bytes[i..].starts_with(b"Box")
        && (i == 0 || !is_ident(bytes[i - 1]))
        && !bytes.get(i + 3).is_some_and(|byte| is_ident(*byte))
}

fn dyn_after_box(bytes: &[u8], mut j: usize) -> bool {
    j = skip_ws(bytes, j);
    if j >= bytes.len() || bytes[j] != b'<' {
        return false;
    }
    j = skip_gap(bytes, j + 1);
    bytes[j..].starts_with(b"dyn") && !bytes.get(j + 3).is_some_and(|byte| is_ident(*byte))
}

fn skip_gap(bytes: &[u8], mut i: usize) -> usize {
    loop {
        if i >= bytes.len() {
            return i;
        }
        let next = skip_ws(bytes, i);
        if next != i {
            i = next;
            continue;
        }
        if bytes[i..].starts_with(b"//") {
            i += 2;
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if bytes[i..].starts_with(b"/*") {
            i += 2;
            while i + 1 < bytes.len() && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            if i + 1 < bytes.len() {
                i += 2;
            } else {
                return bytes.len();
            }
            continue;
        }
        return i;
    }
}

fn skip_ws(bytes: &[u8], mut i: usize) -> usize {
    while i < bytes.len() && bytes[i].is_ascii_whitespace() {
        i += 1;
    }
    i
}

fn is_ident(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}
