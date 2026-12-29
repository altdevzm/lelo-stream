// Wirecast-RS GPU Compositor & Chroma Key WGSL Shader (wgpu)

struct LayerUniforms {
    pos_scale: vec4<f32>,       // xy = pos, zw = scale
    crop_lrtb: vec4<f32>,       // left, right, top, bottom
    color_adj: vec4<f32>,       // brightness, contrast, gamma, saturation
    key_color_thresh: vec4<f32>,// rgb = chroma key color, a = threshold
    key_params: vec4<f32>,      // x = enabled, y = spill_suppression, z = opacity, w = hue_shift
};

@group(0) @binding(0) var layer_tex: texture_2d<f32>;
@group(0) @binding(1) var layer_sampler: sampler;
@group(0) @binding(2) var<uniform> u: LayerUniforms;

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) vid: u32) -> VsOut {
    var positions = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, -1.0), vec2<f32>(1.0, 1.0),
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, 1.0), vec2<f32>(-1.0, 1.0)
    );
    var uvs = array<vec2<f32>, 6>(
        vec2<f32>(0.0, 1.0), vec2<f32>(1.0, 1.0), vec2<f32>(1.0, 0.0),
        vec2<f32>(0.0, 1.0), vec2<f32>(1.0, 0.0), vec2<f32>(0.0, 0.0)
    );
    var out: VsOut;
    let p = positions[vid] * u.pos_scale.zw + u.pos_scale.xy;
    out.pos = vec4<f32>(p, 0.0, 1.0);
    out.uv = uvs[vid];
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    if (in.uv.x < u.crop_lrtb.x || in.uv.x > (1.0 - u.crop_lrtb.y) ||
        in.uv.y < u.crop_lrtb.z || in.uv.y > (1.0 - u.crop_lrtb.w)) {
        discard;
    }
    var c = textureSample(layer_tex, layer_sampler, in.uv);

    // Brightness, contrast, gamma, saturation
    var rgb = (c.rgb - vec3<f32>(0.5)) * u.color_adj.y + vec3<f32>(0.5) + vec3<f32>(u.color_adj.x);
    rgb = pow(max(rgb, vec3<f32>(0.0)), vec3<f32>(1.0 / max(u.color_adj.z, 0.1)));
    let luma = dot(rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
    rgb = mix(vec3<f32>(luma), rgb, u.color_adj.w);

    var alpha = c.a * u.key_params.z;

    // Chroma Key (green/blue screen) with spill suppression
    if (u.key_params.x > 0.5) {
        let key_rgb = u.key_color_thresh.rgb;
        let dist = distance(rgb, key_rgb);
        let thresh = max(u.key_color_thresh.a, 0.01);
        let mask = smoothstep(thresh * 0.65, thresh * 1.15, dist);
        alpha = alpha * mask;
        let spill = u.key_params.y;
        rgb.g = mix(rgb.g, min(rgb.g, max(rgb.r, rgb.b)), spill * (1.0 - mask * 0.5));
    }

    return vec4<f32>(clamp(rgb, vec3<f32>(0.0), vec3<f32>(1.0)), clamp(alpha, 0.0, 1.0));
}
