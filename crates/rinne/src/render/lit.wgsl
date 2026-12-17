struct Frame {
    view_proj: mat4x4<f32>,
}

struct Material {
    base_color: vec4<f32>,
}

struct Model {
    rows: array<vec4<f32>, 3>,
}

@group(0) @binding(0) var<uniform> frame: Frame;
@group(1) @binding(0) var<uniform> material: Material;
@group(2) @binding(0) var<storage, read> models: array<Model>;

struct VertexIn {
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
}

struct VertexOut {
    @builtin(position) clip: vec4<f32>,
}

@vertex
fn vs_main(in: VertexIn, @builtin(instance_index) instance: u32) -> VertexOut {
    let model = models[instance];
    let p = vec4<f32>(in.pos, 1.0);
    let world = vec4<f32>(
        dot(model.rows[0], p),
        dot(model.rows[1], p),
        dot(model.rows[2], p),
        1.0,
    );
    var out: VertexOut;
    out.clip = frame.view_proj * world;
    return out;
}

@fragment
fn fs_main() -> @location(0) vec4<f32> {
    return material.base_color;
}
