mod scan;

use scan::*;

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
