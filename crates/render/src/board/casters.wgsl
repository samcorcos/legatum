// After light.wgsl. How high everything stands that the sun sees, in squares of its picture. A place reads it once to know
// whether anything near could shade it and how soft that shadow is.
@group(1) @binding(0) var seen: texture_depth_2d;
@group(1) @binding(1) var heights: texture_2d<f32>;
@group(1) @binding(2) var point_sampler: sampler;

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
    let inv_size = 1./f32(textureDimensions(seen).x);
    let first = vec2i(at.xy)*SQUARE;
    let dx = 2.*inv_size*x.x;
    let dy = -2.*inv_size*y.x;
    let base0 = ((-1.+inv_size)-x.y)*x.x+((1.-inv_size)-y.y)*y.x-z.y*z.x;
    let tile_base = base0+f32(first.x)*dx+f32(first.y)*dy;
    let quad_off = vec4(dy,dx+dy,dx,0.);
    var out = vec2(-99.,999.);
    for (var qy = 0; qy < SQUARE/2; qy++) {
        let row_base = tile_base+f32(qy*2)*dy;
        let v = (f32(first.y+qy*2)+1.)*inv_size;
        for (var qx = 0; qx < SQUARE/2; qx++) {
            let u = (f32(first.x+qx*2)+1.)*inv_size;
            let d = textureGather(seen,point_sampler,vec2(u,v));
            let h = select(vec4(row_base+f32(qx*2)*dx)+quad_off+d*z.x,vec4(-99.),d == vec4(1.));
            out.x = max(out.x,max(max(h.x,h.y),max(h.z,h.w)));
            out.y = min(out.y,min(min(h.x,h.y),min(h.z,h.w)));
        }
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
