use glam::Vec3;

#[test]
fn orbit_smoke_logs_the_capsule_eye() {
    let out = super::run("orbit", None);
    let err = super::stderr(&out);
    assert!(out.status.success(), "{err}");
    assert!(out.stdout.is_empty(), "logs must not go to stdout");
    let eye = eye_after(&err, "orbit_eye ");
    let expect = expected_orbit_eye();
    let miss = eye - expect;
    assert!(miss.length() < 1.0e-3, "{eye:?} {expect:?} {err}");
}

#[test]
fn bare_smoke_keeps_the_view_yaw_without_a_spawned_rig() {
    let out = super::run("bare", None);
    let err = super::stderr(&out);
    assert!(out.status.success(), "{err}");
    assert!(out.stdout.is_empty(), "logs must not go to stdout");
    let yaw = super::finite_after(&err, "bare_yaw ");
    let expect = f64::from(
        rinne::camera::CameraRig::from_rotation(rinne::render::CameraView::default().rot).yaw,
    );
    assert!(yaw.abs() > 0.2, "{yaw} {err}");
    assert!((yaw - expect).abs() < 1.0e-3, "{yaw} {expect} {err}");
}

fn expected_orbit_eye() -> Vec3 {
    let center_y = 0.9;
    let offset_y = 1.5 - center_y;
    let rig = rinne::camera::CameraRig::from_rotation(rinne::render::CameraView::default().rot);
    let rot = rig.rotation();
    let pivot = Vec3::new(0.0, center_y + offset_y, 0.0);
    pivot - rot * Vec3::NEG_Z * rig.tp.distance + rot * Vec3::X * rig.tp.shoulder
}

fn eye_after(err: &str, marker: &str) -> Vec3 {
    let Some((_, rest)) = err.split_once(marker) else {
        panic!("{err}");
    };
    let mut nums = rest.split_whitespace();
    let parse = |token: Option<&str>| {
        token
            .unwrap_or_else(|| panic!("{marker} missing in {err}"))
            .parse::<f32>()
            .unwrap_or_else(|_| panic!("{marker} is not a number in {err}"))
    };
    Vec3::new(parse(nums.next()), parse(nums.next()), parse(nums.next()))
}
