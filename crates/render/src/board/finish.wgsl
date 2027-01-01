// After light.wgsl's `Board` and `dither`. Contact shade: what the depth picture says stands close by darkens a place. It is
// worked out at half size, smoothed, and laid over the picture.
@group(1) @binding(0) var depth: texture_depth_multisampled_2d;
@group(1) @binding(1) var picture: texture_2d<f32>;
@group(1) @binding(2) var shade: texture_2d<f32>;
@group(1) @binding(3) var soft: sampler;
@vertex fn whole(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    return vec4(vec2f(f32(i32(i&1u)*4-1),f32(i32(i>>1u)*4-1)),0.,1.);
}
fn place(at: vec2i) -> vec3f {
    let size = vec2i(textureDimensions(depth));
    let a = clamp(at,vec2(0),size-1);
    let q = board.back*vec4((vec2f(a)+.5)/vec2f(size)*vec2(2.,-2.)+vec2(-1.,1.),textureLoad(depth,a,0),1.);
    return q.xyz/q.w;
}
// The shorter of the steps to the two places beside this one, which stays on the same thing. At the picture's edge there is no
// place on one side, and that step is nothing.
fn shorter(a: vec3f, b: vec3f) -> vec3f {
    let aa = dot(a,a);
    let bb = dot(b,b);
    return select(a,b,aa == 0. || (bb > 0. && bb < aa));
}
@fragment fn contact(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let c = 2*vec2i(at.xy);
    let p = place(c);
    let r = place(c+vec2(2,0))-p;
    let l = p-place(c-vec2(2,0));
    let d = place(c+vec2(0,2))-p;
    let u = p-place(c-vec2(0,2));
    let to_eye = board.eye-p;
    var n = normalize(cross(shorter(d,u),shorter(r,l)));
    n *= sign(dot(n,to_eye));
    let away = length(to_eye);
    let reach = 11.;
    let wide = clamp(reach*board.reach.w/away,6.,150.);
    let turn = 6.2831853*dither(at.xy);
    // What rises gently, as a hill does, counts for little: the shade is for things that stand.
    var sum = 0.;
    for (var i = 0; i < 14; i++) {
        let a = turn+2.3999632*f32(i);
        let v = place(c+vec2i(vec2(cos(a),sin(a))*(f32(i)+.5)/14.*wide))-p;
        let vv = dot(v,v);
        sum += max(0.,dot(v,n)-.12-.0003*away-.3*sqrt(vv))*max(0.,1.-vv/(reach*reach))/(sqrt(vv)+.4);
    }
    return vec4(max(0.,1.-sum*.6),away/6000.,0.,1.);
}
@fragment fn calm(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let c = vec2i(at.xy);
    let m = textureLoad(shade,c,0);
    let last = vec2i(textureDimensions(shade))-1;
    var s = 0.;
    var w = 0.;
    for (var y = -2; y < 2; y++) {
        for (var x = -2; x < 2; x++) {
            let t = textureLoad(shade,clamp(c+vec2(x,y),vec2(0),last),0);
            let k = max(.001,1.-abs(t.y-m.y)*900.);
            s += t.x*k;
            w += k;
        }
    }
    return vec4(s/w,m.y,0.,1.);
}
@fragment fn laid(@builtin(position) at: vec4f) -> @location(0) vec4f {
    // The fog of war shows as little alpha: what stands close by does not darken it, or the land under it would show.
    let c = textureLoad(picture,vec2i(at.xy),0);
    let s = textureSampleLevel(shade,soft,at.xy/vec2f(textureDimensions(picture)),0.).x;
    return vec4(c.rgb*mix(vec3(1.),vec3(s,s,mix(s,1.,.08)),.85*c.a*(1.-board.empire.x)),1.);
}

// Low presents the smaller scene without the two contact shade passes.
struct Screen {
    @builtin(position) pos: vec4f,
    @location(0) uv: vec2f,
}
@vertex fn stretch(@builtin(vertex_index) i: u32) -> Screen {
    let uv = vec2f(f32((i&1u)*2u),f32(i&2u));
    return Screen(vec4(uv*vec2(2.,-2.)+vec2(-1.,1.),0.,1.),uv);
}
@fragment fn plain(in: Screen) -> @location(0) vec4f {
    return vec4(textureSampleLevel(picture,soft,in.uv,0.).rgb,1.);
}
