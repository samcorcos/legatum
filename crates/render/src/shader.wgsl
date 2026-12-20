struct Globals {
    matrix: mat4x4<f32>,
};
@group(0) @binding(0) var<uniform> globals: Globals;
@group(0) @binding(2) var atlas: texture_2d<f32>;
@group(0) @binding(3) var smp: sampler;
@group(1) @binding(0) var chunk: texture_2d<f32>;

// Half a texel of a 512 px chunk: chunk samples stay inside the chunk (the sampler repeats).
const CHUNK_EDGE: f32 = 0.5 / 512.0;

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) color: vec4<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) @interpolate(flat) style: vec4<u32>,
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
    // Sample up front: sampling must stay in uniform control flow.
    let s = textureSample(atlas, smp, in.uv);
    let ch = textureSample(chunk, smp, clamp(in.uv, vec2<f32>(CHUNK_EDGE), vec2<f32>(1.0 - CHUNK_EDGE)));
    let fogged = in.style.z == 1u;
    var out: vec4<f32>;
    if in.style.x == 1u {
        // Premultiplied sprite: fog the colour, keep the coverage.
        var c = s.rgb;
        if fogged && s.a > 0.0 { c = fog(c / s.a) * s.a; }
        out = vec4<f32>(c, s.a);
    } else if in.style.x == 2u {
        // A painted land chunk (premultiplied, fog already painted in).
        out = ch;
    } else {
        out = vec4<f32>(in.color.rgb * in.color.a, in.color.a);
    }
    return out;
}
