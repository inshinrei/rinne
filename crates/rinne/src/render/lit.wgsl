struct Frame {
    view_proj: mat4x4<f32>,
    eye: vec3<f32>,
    sun_dir: vec3<f32>,
    sun_radiance: vec3<f32>,
    hemi_sky: vec3<f32>,
    hemi_ground: vec3<f32>,
}

struct Material {
    base_color: vec4<f32>,
    unlit: u32,
    grid_on: u32,
    minor: f32,
    major: f32,
    minor_strength: f32,
    major_strength: f32,
    fade_start: f32,
    pad: f32,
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
    @location(0) world_n: vec3<f32>,
    @location(1) world_pos: vec3<f32>,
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
    let a00 = model.rows[0].x;
    let a01 = model.rows[0].y;
    let a02 = model.rows[0].z;
    let a10 = model.rows[1].x;
    let a11 = model.rows[1].y;
    let a12 = model.rows[1].z;
    let a20 = model.rows[2].x;
    let a21 = model.rows[2].y;
    let a22 = model.rows[2].z;
    let c00 = a11 * a22 - a12 * a21;
    let c01 = a12 * a20 - a10 * a22;
    let c02 = a10 * a21 - a11 * a20;
    let c10 = a21 * a02 - a22 * a01;
    let c11 = a22 * a00 - a20 * a02;
    let c12 = a20 * a01 - a21 * a00;
    let c20 = a01 * a12 - a02 * a11;
    let c21 = a02 * a10 - a00 * a12;
    let c22 = a00 * a11 - a01 * a10;
    let n = in.normal;
    var out: VertexOut;
    out.clip = frame.view_proj * world;
    out.world_n = vec3<f32>(
        c00 * n.x + c01 * n.y + c02 * n.z,
        c10 * n.x + c11 * n.y + c12 * n.z,
        c20 * n.x + c21 * n.y + c22 * n.z,
    );
    out.world_pos = world.xyz;
    return out;
}

fn axis_coverage(coord: f32, spacing: f32) -> f32 {
    if spacing <= 0.0 {
        return 0.0;
    }
    let fw = max(fwidth(coord), 1e-6);
    let dist = abs(fract(coord / spacing + 0.5) - 0.5) * spacing;
    let half = 0.6 * fw;
    return 1.0 - smoothstep(0.0, half, dist);
}

fn grid2(coord: vec2<f32>, spacing: f32) -> f32 {
    return max(axis_coverage(coord.x, spacing), axis_coverage(coord.y, spacing));
}

fn plane_coverage(p: vec3<f32>, n: vec3<f32>, spacing: f32) -> f32 {
    let an = abs(n);
    let on_x = grid2(p.yz, spacing);
    let on_y = grid2(p.xz, spacing);
    let on_z = grid2(p.xy, spacing);
    let peak = max(an.x, max(an.y, an.z));
    if peak > 0.9 {
        if an.x == peak {
            return on_x;
        }
        if an.y == peak {
            return on_y;
        }
        return on_z;
    }
    let w = n * n;
    return (w.x * on_x + w.y * on_y + w.z * on_z) / (w.x + w.y + w.z);
}

fn grid_factor(n: vec3<f32>, p: vec3<f32>) -> f32 {
    if material.grid_on == 0u {
        return 1.0;
    }
    let dist = length(p - frame.eye);
    let t = smoothstep(material.fade_start, material.fade_start * 2.0, dist);
    let minor_s = material.minor_strength * (1.0 - t);
    let l_minor = plane_coverage(p, n, material.minor);
    let l_major = plane_coverage(p, n, material.major);
    return max(0.0, 1.0 - minor_s * l_minor - material.major_strength * l_major);
}

@fragment
fn fs_main(in: VertexOut) -> @location(0) vec4<f32> {
    let n = normalize(in.world_n);
    let albedo = material.base_color.rgb * grid_factor(n, in.world_pos);
    let sun_len = length(frame.sun_dir);
    var ndotl = 0.0;
    if sun_len != 0.0 {
        ndotl = max(dot(n, normalize(-frame.sun_dir)), 0.0);
    }
    let hemi = mix(
        frame.hemi_ground,
        frame.hemi_sky,
        clamp(n.y, -1.0, 1.0) * 0.5 + 0.5,
    );
    var rgb = albedo * (hemi + frame.sun_radiance * ndotl);
    if material.unlit != 0u {
        rgb = albedo;
    }
    return vec4<f32>(rgb, material.base_color.a);
}
