struct Frame {
    view_proj: mat4x4<f32>,
    eye: vec3<f32>,
    sun_dir: vec3<f32>,
    sun_radiance: vec3<f32>,
    hemi_sky: vec3<f32>,
    hemi_ground: vec3<f32>,
}

struct VsOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) @interpolate(flat) color: u32,
}

@group(0) @binding(0) var<uniform> frame: Frame;

@vertex
fn vs_main(@location(0) pos: vec3<f32>, @location(1) color: u32) -> VsOut {
    var out: VsOut;
    out.clip = frame.view_proj * vec4<f32>(pos, 1.0);
    out.color = color;
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    return unpack4x8unorm(in.color);
}
