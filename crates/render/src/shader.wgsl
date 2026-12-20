struct Globals {
    matrix: mat4x4<f32>,
};
@group(0) @binding(0) var<uniform> globals: Globals;
@group(0) @binding(1) var ground: texture_2d_array<f32>;
@group(0) @binding(2) var atlas: texture_2d<f32>;
@group(0) @binding(3) var smp: sampler;
@group(0) @binding(4) var rock_detail: texture_2d<f32>;
@group(1) @binding(0) var relief: texture_2d<f32>;
@group(1) @binding(1) var relief_rock: texture_2d<f32>;

// World px one repeat of the rock detail covers (512 texels at relief::ROCK_DETAIL_TEXELS per world px).
const ROCK_WORLD: f32 = 128.0;

// World pixels one repeat of a ground texture covers (art::GROUND_WORLD).
const GROUND_WORLD: f32 = 360.0;

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) color: vec4<f32>,
    @location(1) world: vec2<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) @interpolate(flat) style: vec4<u32>,
};

fn srgb_to_linear(c: vec3<f32>) -> vec3<f32> {
    let lo = c / 12.92;
    let hi = pow((c + 0.055) / 1.055, vec3<f32>(2.4));
    return select(hi, lo, c <= vec3<f32>(0.04045));
}

@vertex
fn vs_main(
    @location(0) pos: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) style: vec4<u32>,
) -> VsOut {
    var out: VsOut;
    out.pos = globals.matrix * vec4<f32>(pos, 0.0, 1.0);
    // Vertex colours are sRGB bytes; targets are sRGB, so blend in linear light.
    out.color = vec4<f32>(srgb_to_linear(color.rgb), color.a);
    out.world = pos;
    out.uv = uv;
    out.style = style;
    return out;
}

// Remembered terrain in fog: desaturated 20%, then a parchment tint at 34% (palette::fogged).
fn fog(c: vec3<f32>) -> vec3<f32> {
    let grey = dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
    let desat = mix(c, vec3<f32>(grey), 0.2);
    return mix(desat, srgb_to_linear(vec3<f32>(0.961, 0.933, 0.859)), 0.34);
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    // Sample both textures up front: sampling must stay in uniform control flow.
    let g = textureSample(ground, smp, in.world / GROUND_WORLD, i32(in.style.y));
    let s = textureSample(atlas, smp, in.uv);
    let rel = textureSample(relief, smp, in.uv);
    let rock = textureSample(relief_rock, smp, in.uv).a;
    let detail = textureSample(rock_detail, smp, in.world / ROCK_WORLD).rgb;
    let fogged = in.style.z == 1u;
    var out: vec4<f32>;
    if in.style.x == 1u {
        var c = g.rgb * in.color.rgb;
        if fogged { c = fog(c); }
        out = vec4<f32>(c, 1.0);
    } else if in.style.x == 2u {
        // Premultiplied sprite: fog the colour, keep the coverage.
        var c = s.rgb;
        if fogged && s.a > 0.0 { c = fog(c / s.a) * s.a; }
        out = vec4<f32>(c, s.a);
    } else if in.style.x == 3u {
        // Shaded relief, with the rock surface multiplied over its rock only (terrain.ts rockPattern).
        var c = rel.rgb * mix(vec3<f32>(1.0), detail, rock);
        if fogged { c = fog(c / max(rel.a, 0.001)) * rel.a; }
        out = vec4<f32>(c, rel.a);
    } else {
        out = vec4<f32>(in.color.rgb * in.color.a, in.color.a);
    }
    return out;
}
