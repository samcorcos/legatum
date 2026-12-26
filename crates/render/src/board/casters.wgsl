// After light.wgsl. How high everything stands that the sun sees, in squares of its picture. A place reads it once to know
// whether anything near could shade it and how soft that shadow is.
@group(1) @binding(0) var seen: texture_depth_2d;
@group(1) @binding(1) var heights: texture_2d<f32>;

@vertex fn whole(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    return vec4(vec2f(f32(i32(i&1u)*4-1),f32(i32(i>>1u)*4-1)),0.,1.);
}
// One of the sun view's own directions: its share of a map unit's height, then the shift undone.
fn climb(i: i32) -> vec2f {
    let m = board.sun_view;
    let axis = vec3(m[0][i],m[1][i],m[2][i]);
    return vec2(axis.z/dot(axis,axis),m[3][i]);
}
// The tallest and the lowest in a square, in map units.
@fragment fn gathered(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let x = climb(0);
    let y = climb(1);
    let z = climb(2);
    let size = f32(textureDimensions(seen).x);
    let first = vec2i(at.xy)*SQUARE;
    var out = vec2(-99.,999.);
    for (var k = 0; k < SQUARE*SQUARE; k++) {
        let t = first+vec2(k%SQUARE,k/SQUARE);
        let d = textureLoad(seen,t,0);
        let c = (vec2f(t)+.5)/size*vec2(2.,-2.)+vec2(-1.,1.);
        // The sun sees nothing at all here.
        let h = select((c.x-x.y)*x.x+(c.y-y.y)*y.x+(d-z.y)*z.x,-99.,d == 1.);
        out = vec2(max(out.x,h),min(out.y,h));
    }
    return vec4(out,0.,1.);
}
// The same for all that lies within the softest shadow's reach, and a square more for the filter between them.
@fragment fn spread(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let last = vec2i(textureDimensions(heights))-1;
    let reach = min(vec2i(ceil(SOFTEST*board.reach.xy*vec2f(last+1))),vec2(6))+1;
    var out = vec2(-99.,999.);
    for (var y = -reach.y; y <= reach.y; y++) {
        for (var x = -reach.x; x <= reach.x; x++) {
            let h = textureLoad(heights,clamp(vec2i(at.xy)+vec2(x,y),vec2(0),last),0).xy;
            out = vec2(max(out.x,h.x),min(out.y,h.y));
        }
    }
    return vec4(out,0.,1.);
}
