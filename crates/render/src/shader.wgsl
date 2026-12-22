struct Globals {
    matrix: mat4x4<f32>,
};
@group(0) @binding(0) var<uniform> globals: Globals;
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

@vertex
fn vs_main(
    @location(0) pos: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) style: vec4<u32>,
) -> VsOut {
    var out: VsOut;
    out.pos = globals.matrix * vec4<f32>(pos, 0.0, 1.0);
    if style.x == 3u {
        // The vignette stays with the screen, not the map: its corners are already in clip space.
        out.pos = vec4<f32>(pos, 0.0, 1.0);
    }
    // Colours stay sRGB-encoded and the target is not an sRGB format, so blending happens on the encoded values, as a
    // browser canvas blends: soft edges and washes come out as on the web.
    out.color = color;
    out.uv = uv;
    out.style = style;
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    // Sample up front: sampling must stay in uniform control flow.
    let ch = textureSample(chunk, smp, clamp(in.uv, vec2<f32>(CHUNK_EDGE), vec2<f32>(1.0 - CHUNK_EDGE)));
    let sp = textureSample(chunk, smp, in.uv);
    var out: vec4<f32>;
    if in.style.x == 2u {
        // A painted land chunk (premultiplied, fog already painted in).
        out = ch;
    } else if in.style.x == 1u {
        // A painted piece (a unit, a banner; premultiplied, with a clear rim), at the vertex colour's opacity.
        out = sp * in.color.a;
    } else if in.style.x == 3u {
        // The vignette (`render.ts`): clear to 0.55 of the way out, then darkening to the vertex colour's opacity. The
        // web's circle of radius 0.72 in a unit square centred a little low, stretched over the viewport.
        let d = length(in.uv - vec2<f32>(0.5, 0.52)) / 0.72;
        let a = in.color.a * clamp((d - 0.55) / 0.45, 0.0, 1.0);
        out = vec4<f32>(in.color.rgb * a, a);
    } else {
        out = vec4<f32>(in.color.rgb * in.color.a, in.color.a);
    }
    return out;
}
