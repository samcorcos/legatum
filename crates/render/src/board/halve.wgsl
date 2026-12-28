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
// Whether a line, such as a border, crosses a block of the page's marks or half a block round it. Tints are far paler.
@fragment fn lines(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let size = vec2i(textureDimensions(above));
    let block = vec2f(size)/vec2f(max(size/8,vec2(1)));
    let from_ = max(vec2i((at.xy-1.)*block),vec2(0));
    let to = min(vec2i(ceil((at.xy+1.)*block)),size);
    var most = 0.;
    for (var y = from_.y; y < to.y; y++) {
        for (var x = from_.x; x < to.x; x++) { most = max(most,textureLoad(above,vec2(x,y),0).a); }
    }
    return vec4(step(.35,most));
}
