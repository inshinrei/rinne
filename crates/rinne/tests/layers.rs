use std::fs;
use std::path::{Path, PathBuf};

const LAYERS: &[(&str, u8)] = &[
    ("time", 0),
    ("platform", 0),
    ("config", 0),
    ("diag", 0),
    ("mem", 0),
    ("math", 0),
    ("world", 1),
    ("assets", 1),
    ("input", 1),
    ("physics", 2),
    ("render", 2),
    ("audio", 2),
    ("camera", 2),
    ("character", 3),
    ("parkour", 3),
    ("animation", 3),
    ("app", 4),
    ("level", 4),
    ("ui", 4),
    ("tooling", 4),
];

/// Modules the headless simulation links (engine.md D1, option C): no GPU, window or audio.
const HEADLESS: &[&str] = &["world", "physics", "character", "parkour", "config"];
const HEADLESS_FORBIDDEN: &[&str] = &["render", "audio", "platform"];

#[test]
fn import_of_a_higher_layer_fails() {
    assert_eq!(
        import_offenders("use crate::render::Mesh;", 0),
        names(&["render"])
    );
}

#[test]
fn import_of_a_lower_layer_passes() {
    assert_eq!(
        import_offenders("use crate::time::Time;", 2),
        Vec::<String>::new()
    );
}

#[test]
fn import_of_the_same_layer_passes() {
    assert_eq!(
        import_offenders("use crate::character::Move;", 3),
        Vec::<String>::new()
    );
}

#[test]
fn line_comment_is_not_an_import() {
    assert_eq!(
        import_offenders("// use crate::app::run", 0),
        Vec::<String>::new()
    );
    assert_eq!(
        import_offenders("// kept\nuse crate::app::Run;", 0),
        names(&["app"])
    );
}

#[test]
fn block_comment_is_not_an_import() {
    assert_eq!(
        import_offenders("/* use crate::app::run */ use crate::render::Mesh;", 0),
        names(&["render"])
    );
}

#[test]
fn inline_path_to_a_higher_layer_fails() {
    assert_eq!(
        import_offenders("pub fn f() -> Option<crate::app::App> { None }", 0),
        names(&["app"])
    );
    assert_eq!(
        import_offenders("fn f() { crate::render::draw(); }", 2),
        Vec::<String>::new()
    );
    assert_eq!(
        import_offenders("macro_rules! m { () => { $crate::app::run() } }", 0),
        names(&["app"])
    );
}

#[test]
fn restricted_visibility_is_not_an_import() {
    assert_eq!(
        import_offenders("pub(crate) fn f() {}\npub(crate) use crate::time::Time;", 0),
        Vec::<String>::new()
    );
}

#[test]
fn nested_block_comment_is_not_an_import() {
    assert_eq!(
        import_offenders(
            "/* a /* b */ use crate::app::run; */ use crate::time::Time;",
            0
        ),
        Vec::<String>::new()
    );
}

#[test]
fn string_literal_is_not_code() {
    assert_eq!(
        import_offenders("const S: &str = \"use crate::app::run;\";", 0),
        Vec::<String>::new()
    );
    assert_eq!(
        import_offenders("const S: &str = r#\"use crate::app::run;\"#;", 0),
        Vec::<String>::new()
    );
}

#[test]
fn comment_marker_inside_a_literal_does_not_hide_an_import() {
    assert_eq!(
        import_offenders(
            "const A: &str = \"/*\";\nuse crate::app::run;\nconst B: &str = \"*/\";",
            0
        ),
        names(&["app"])
    );
    assert_eq!(
        import_offenders("const A: &str = \"//\"; use crate::app::run;", 0),
        names(&["app"])
    );
}

#[test]
fn char_literal_and_lifetime_do_not_confuse_the_lexer() {
    assert_eq!(
        import_offenders("const Q: char = '\"';\nuse crate::app::run;", 0),
        names(&["app"])
    );
    assert_eq!(
        import_offenders("fn f<'a>(x: &'a str) {}\nuse crate::app::run;", 0),
        names(&["app"])
    );
    assert_eq!(
        import_offenders("const N: char = '\\n'; use crate::app::run;", 0),
        names(&["app"])
    );
}

#[test]
fn group_of_lower_layers_passes() {
    assert_eq!(
        import_offenders("use crate::{time, mem};", 0),
        Vec::<String>::new()
    );
}

#[test]
fn group_reports_only_the_higher_layer() {
    assert_eq!(
        import_offenders("use crate::{time, app};", 0),
        names(&["app"])
    );
}

#[test]
fn nested_group_uses_the_first_identifier() {
    assert_eq!(
        import_offenders("use crate::{time::{app}, mem};", 0),
        Vec::<String>::new()
    );
}

#[test]
fn reexport_of_a_lower_layer_passes() {
    assert_eq!(
        import_offenders("pub use crate::world::Transform;", 4),
        Vec::<String>::new()
    );
}

#[test]
fn unknown_module_fails() {
    assert_eq!(
        import_offenders("use crate::gameplay::State;", 4),
        names(&["gameplay"])
    );
}

#[test]
fn headless_module_importing_render_fails() {
    assert_eq!(
        headless_offenders("character", "use crate::render::Mesh;"),
        names(&["render"])
    );
    assert_eq!(
        headless_offenders("physics", "use crate::{world, audio};"),
        names(&["audio"])
    );
    assert_eq!(
        headless_offenders("world", "use crate::platform::Window;"),
        names(&["platform"])
    );
    assert_eq!(
        headless_offenders("config", "use crate::render::Mesh;"),
        names(&["render"])
    );
}

#[test]
fn headless_module_importing_a_sim_layer_passes() {
    assert_eq!(
        headless_offenders("parkour", "use crate::{character, physics, input, world};"),
        Vec::<String>::new()
    );
    assert_eq!(
        headless_offenders("world", "use crate::config::EngineConfig;"),
        Vec::<String>::new()
    );
}

#[test]
fn gpu_module_importing_render_passes() {
    assert_eq!(
        headless_offenders("app", "use crate::render::Mesh;"),
        Vec::<String>::new()
    );
}

#[test]
fn headless_tables_name_real_modules() {
    for name in HEADLESS.iter().chain(HEADLESS_FORBIDDEN) {
        assert!(rank(name).is_some(), "{name} is not in LAYERS");
    }
}

#[test]
fn each_layer_needs_a_file_and_a_pub_mod() {
    let present = layer_names();
    assert_eq!(
        structure_offenders(&present, &present),
        Vec::<String>::new()
    );

    let mut without_math = present.clone();
    without_math.retain(|name| name != "math");
    assert_eq!(
        structure_offenders(&without_math, &present),
        names(&["math"])
    );
    assert_eq!(
        structure_offenders(&present, &without_math),
        names(&["math"])
    );
}

#[test]
fn a_module_outside_the_table_fails() {
    let present = layer_names();
    let mut extra = present.clone();
    extra.push("gameplay".to_string());
    assert_eq!(structure_offenders(&extra, &present), names(&["gameplay"]));
    assert_eq!(structure_offenders(&present, &extra), names(&["gameplay"]));
}

#[test]
fn source_tree_matches_the_layer_table() {
    assert_eq!(tree_offenders(), Vec::<String>::new());
}

fn names(modules: &[&str]) -> Vec<String> {
    modules.iter().copied().map(str::to_string).collect()
}

fn layer_names() -> Vec<String> {
    LAYERS.iter().map(|(name, _)| (*name).to_string()).collect()
}

fn rank(module: &str) -> Option<u8> {
    LAYERS
        .iter()
        .find_map(|&(name, layer)| (name == module).then_some(layer))
}

fn import_offenders(source: &str, importer_rank: u8) -> Vec<String> {
    let mut offenders = Vec::new();
    for module in imported_modules(&tokenize(&strip_comments(source))) {
        let allowed = matches!(rank(&module), Some(imported) if imported <= importer_rank);
        if !allowed {
            push_unique(&mut offenders, module);
        }
    }
    offenders
}

fn headless_offenders(importer: &str, source: &str) -> Vec<String> {
    let mut offenders = Vec::new();
    if HEADLESS.contains(&importer) {
        for module in imported_modules(&tokenize(&strip_comments(source))) {
            if HEADLESS_FORBIDDEN.contains(&module.as_str()) {
                push_unique(&mut offenders, module);
            }
        }
    }
    offenders
}

fn structure_offenders(declared: &[String], file_modules: &[String]) -> Vec<String> {
    let mut offenders = Vec::new();
    for &(name, _) in LAYERS {
        let has_file = file_modules.iter().any(|file| file == name);
        let has_mod = declared.iter().any(|item| item == name);
        if !has_file || !has_mod {
            push_unique(&mut offenders, name.to_string());
        }
    }
    for name in declared.iter().chain(file_modules) {
        if rank(name).is_none() {
            push_unique(&mut offenders, name.clone());
        }
    }
    offenders
}

fn tree_offenders() -> Vec<String> {
    let src = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src");
    let lib_source = fs::read_to_string(src.join("lib.rs")).expect("read src/lib.rs");
    let declared = declared_modules(&lib_source);
    let mut file_modules = Vec::new();
    let mut imports = Vec::new();
    for file in rust_files(&src) {
        let Some(module) = module_name(&src, &file) else {
            continue;
        };
        if let Some(importer_rank) = rank(&module) {
            let source = fs::read_to_string(&file)
                .unwrap_or_else(|error| panic!("read {}: {error}", file.display()));
            imports.extend(import_offenders(&source, importer_rank));
            imports.extend(headless_offenders(&module, &source));
        }
        push_unique(&mut file_modules, module);
    }
    let mut offenders = structure_offenders(&declared, &file_modules);
    for name in imports {
        push_unique(&mut offenders, name);
    }
    offenders
}

fn push_unique(names: &mut Vec<String>, name: String) {
    if !names.contains(&name) {
        names.push(name);
    }
}

fn module_name(src: &Path, file: &Path) -> Option<String> {
    let relative = file.strip_prefix(src).expect("source file is under src");
    let mut components = relative.components();
    let first = components
        .next()
        .expect("relative path has a component")
        .as_os_str()
        .to_string_lossy();
    if components.next().is_none() && first == "lib.rs" {
        return None;
    }
    Some(first.strip_suffix(".rs").unwrap_or(&first).to_string())
}

fn rust_files(dir: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    collect_rust_files(dir, &mut files);
    files.sort();
    files
}

fn collect_rust_files(dir: &Path, files: &mut Vec<PathBuf>) {
    let entries =
        fs::read_dir(dir).unwrap_or_else(|error| panic!("read {}: {error}", dir.display()));
    for entry in entries {
        let path = entry
            .unwrap_or_else(|error| panic!("read {}: {error}", dir.display()))
            .path();
        if path.is_dir() {
            collect_rust_files(&path, files);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            files.push(path);
        }
    }
}

fn declared_modules(source: &str) -> Vec<String> {
    let tokens = tokenize(&strip_comments(source));
    let mut names = Vec::new();
    let mut index = 0;
    while index + 2 < tokens.len() {
        if is_ident(&tokens[index], "pub")
            && is_ident(&tokens[index + 1], "mod")
            && let Tok::Ident(name) = &tokens[index + 2]
        {
            names.push(name.clone());
            index += 3;
            continue;
        }
        index += 1;
    }
    names
}

fn imported_modules(tokens: &[Tok]) -> Vec<String> {
    let mut modules = Vec::new();
    let mut index = 0;
    while index < tokens.len() {
        if !is_use_crate(tokens, index) {
            if is_crate_path(tokens, index)
                && let Some(Tok::Ident(name)) = tokens.get(index + 2)
            {
                modules.push(name.clone());
            }
            index += 1;
            continue;
        }
        index += 3;
        if index >= tokens.len() {
            break;
        }
        if matches!(&tokens[index], Tok::LBrace) {
            index += 1;
            while index < tokens.len() && !matches!(&tokens[index], Tok::RBrace) {
                if matches!(&tokens[index], Tok::Comma) {
                    index += 1;
                    continue;
                }
                let (name, next) = consume_item(tokens, index);
                if let Some(name) = name {
                    modules.push(name);
                }
                index = next;
                if index < tokens.len() && matches!(&tokens[index], Tok::Comma) {
                    index += 1;
                }
            }
        } else {
            let (name, next) = consume_item(tokens, index);
            if let Some(name) = name {
                modules.push(name);
            }
            index = next;
        }
    }
    modules
}

fn consume_item(tokens: &[Tok], index: usize) -> (Option<String>, usize) {
    let (name, next) = item_module(tokens, index);
    let next = if next == index { index + 1 } else { next };
    (name, next)
}

fn item_module(tokens: &[Tok], start: usize) -> (Option<String>, usize) {
    let mut module = None;
    let mut depth = 0;
    let mut index = start;
    while index < tokens.len() {
        match &tokens[index] {
            Tok::LBrace => {
                depth += 1;
                index += 1;
            }
            Tok::RBrace => {
                if depth == 0 {
                    return (module, index);
                }
                depth -= 1;
                index += 1;
            }
            Tok::Comma | Tok::Semi if depth == 0 => return (module, index),
            Tok::Ident(name) if module.is_none() && depth == 0 => {
                module = Some(name.clone());
                index += 1;
            }
            _ => index += 1,
        }
    }
    (module, index)
}

/// `crate::name` anywhere outside a `use` item: a type, a call or a macro path.
fn is_crate_path(tokens: &[Tok], index: usize) -> bool {
    tokens
        .get(index)
        .is_some_and(|token| is_ident(token, "crate"))
        && matches!(tokens.get(index + 1), Some(Tok::PathSep))
}

fn is_use_crate(tokens: &[Tok], index: usize) -> bool {
    tokens
        .get(index)
        .is_some_and(|token| is_ident(token, "use"))
        && tokens
            .get(index + 1)
            .is_some_and(|token| is_ident(token, "crate"))
        && matches!(tokens.get(index + 2), Some(Tok::PathSep))
}

fn is_ident(token: &Tok, expected: &str) -> bool {
    matches!(token, Tok::Ident(name) if name == expected)
}

enum Tok {
    Ident(String),
    PathSep,
    LBrace,
    RBrace,
    Comma,
    Semi,
}

fn tokenize(source: &str) -> Vec<Tok> {
    let chars: Vec<char> = source.chars().collect();
    let mut tokens = Vec::new();
    let mut index = 0;
    while index < chars.len() {
        let current = chars[index];
        if current.is_ascii_whitespace() {
            index += 1;
        } else if current == ':' && chars.get(index + 1) == Some(&':') {
            tokens.push(Tok::PathSep);
            index += 2;
        } else if current == '{' {
            tokens.push(Tok::LBrace);
            index += 1;
        } else if current == '}' {
            tokens.push(Tok::RBrace);
            index += 1;
        } else if current == ',' {
            tokens.push(Tok::Comma);
            index += 1;
        } else if current == ';' {
            tokens.push(Tok::Semi);
            index += 1;
        } else if is_ident_start(current) {
            let start = index;
            index += 1;
            while index < chars.len() && is_ident_continue(chars[index]) {
                index += 1;
            }
            tokens.push(Tok::Ident(chars[start..index].iter().collect()));
        } else {
            index += 1;
        }
    }
    tokens
}

fn is_ident_start(current: char) -> bool {
    current.is_ascii_alphabetic() || current == '_'
}

fn is_ident_continue(current: char) -> bool {
    current.is_ascii_alphanumeric() || current == '_'
}

/// Replaces comments (nested block comments included) and string, raw string and
/// char literals with a space, so text inside them is never read as code.
fn strip_comments(source: &str) -> String {
    let bytes = source.as_bytes();
    let mut stripped = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        let rest = &bytes[index..];
        let skipped = if rest.starts_with(b"//") {
            Some(line_comment_len(rest))
        } else if rest.starts_with(b"/*") {
            Some(block_comment_len(rest))
        } else if let Some(len) = raw_string_len(rest) {
            Some(len)
        } else if rest[0] == b'"' {
            Some(string_len(rest))
        } else if rest[0] == b'\'' {
            char_literal_len(rest)
        } else {
            None
        };
        match skipped {
            Some(len) => {
                stripped.push(b' ');
                index += len;
            }
            None => {
                stripped.push(rest[0]);
                index += 1;
            }
        }
    }
    String::from_utf8(stripped).expect("stripping ASCII-delimited spans keeps utf-8")
}

fn line_comment_len(rest: &[u8]) -> usize {
    rest.iter()
        .position(|&byte| byte == b'\n')
        .unwrap_or(rest.len())
}

fn block_comment_len(rest: &[u8]) -> usize {
    let mut depth = 0;
    let mut index = 0;
    while index < rest.len() {
        if rest[index..].starts_with(b"/*") {
            depth += 1;
            index += 2;
        } else if rest[index..].starts_with(b"*/") {
            depth -= 1;
            index += 2;
            if depth == 0 {
                return index;
            }
        } else {
            index += 1;
        }
    }
    rest.len()
}

fn string_len(rest: &[u8]) -> usize {
    let mut index = 1;
    while index < rest.len() {
        match rest[index] {
            b'\\' => index += 2,
            b'"' => return index + 1,
            _ => index += 1,
        }
    }
    rest.len()
}

fn raw_string_len(rest: &[u8]) -> Option<usize> {
    if rest[0] != b'r' {
        return None;
    }
    let hashes = rest[1..].iter().take_while(|&&byte| byte == b'#').count();
    if rest.get(1 + hashes) != Some(&b'"') {
        return None;
    }
    let mut closing = vec![b'"'];
    closing.resize(1 + hashes, b'#');
    let body = &rest[2 + hashes..];
    let end = body
        .windows(closing.len())
        .position(|window| window == closing.as_slice())
        .map_or(rest.len(), |at| 2 + hashes + at + closing.len());
    Some(end)
}

fn char_literal_len(rest: &[u8]) -> Option<usize> {
    if rest.get(1) == Some(&b'\\') {
        let limit = rest.len().min(14);
        return (3..limit).find(|&at| rest[at] == b'\'').map(|at| at + 1);
    }
    (1..=4)
        .find(|&width| {
            rest.get(1 + width) == Some(&b'\'')
                && std::str::from_utf8(&rest[1..1 + width])
                    .is_ok_and(|text| text.chars().count() == 1)
        })
        .map(|width| width + 2)
}
