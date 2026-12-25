@group(0) @binding(0) var above: texture_2d<f32>;
@vertex fn whole(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    return vec4(vec2f(f32(i32(i&1u)*4-1),f32(i32(i>>1u)*4-1)),0.,1.);
}
@fragment fn halve(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let last = vec2i(textureDimensions(above))-1;
    let p = 2*vec2i(at.xy);
    return .25*(textureLoad(above,min(p,last),0)+textureLoad(above,min(p+vec2(1,0),last),0)
              + textureLoad(above,min(p+vec2(0,1),last),0)+textureLoad(above,min(p+vec2(1,1),last),0));
}
