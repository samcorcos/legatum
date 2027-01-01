// The foam round a boat, after light.wgsl and ground_shared.wgsl: a thin broken line where its hull meets the water. It
// widens on the side that dips and draws off the side that lifts.
// `afloat::HULL`: half its length and half its width at the water, and where its middle lies along it.
const HULL = vec3(21.2,4.7,-1.9);
struct Lap {
    @builtin(position) clip: vec4f,
    @location(0) p: vec2f,
    // From the middle of the hull, across it and along it, in units.
    @location(1) at: vec2f,
    // How much shows, and how the boat tips across it and along it.
    @location(2) @interpolate(flat) own: vec4f,
}
// `foot`: its middle, which way it is turned, and how much shows. `tip`: how it tips (`Stand::tip`).
@vertex fn lap(@builtin(vertex_index) i: u32, @location(0) foot: vec4f, @location(1) tip: vec2f, @location(2) beam: f32) -> Lap {
    let at = (vec2(f32(i&1u),f32(i>>1u))*2.-1.)*vec2(beam+4.,max((HULL.x+4.),beam*2.+4.));
    let c = cos(foot.z);
    let s = sin(foot.z);
    let p = foot.xy+mat2x2(c,s,-s,c)*(at+vec2(0.,HULL.z));
    // Just clear of the water's own triangles, as the fish are.
    return Lap(board.view*vec4(p,-1.28,1.),p,at,vec4(foot.w,tip*mat2x2(c,s,-s,c),beam));
}
@fragment fn lap_color(v: Lap) -> @location(0) vec4f {
    let pixel = max(fwidth(v.p.x),fwidth(v.p.y));
    let zoom = 1./pixel;
    // How far outside the hull, which is close to an ellipse there.
    let axes = vec2(v.own.w,HULL.x);
    let far = length(v.at/axes);
    var out = (far-1.)*far/max(length(v.at/(axes*axes)),.001);
    // The landing craft has straight sides and a square ramp.
    if v.own.w > 10. {
        let d = abs(v.at-vec2(0.,1.3))-vec2(v.own.w,23.);
        out = max(d.x,d.y);
    }
    // How far this part of the hull has gone down, from about -1 to 1.
    let dips = -dot(v.own.yz,v.at/max(far,.01));
    let drift = vec2(.35,.2)*board.seconds;
    let mid = grain(v.p+drift,.13,zoom);
    let fine = grain(v.p-.6*drift,.55,zoom);
    let wide = max(1.1+.9*dips+1.6*mid,0.);
    let soft = .35+.6*pixel;
    let whole = smoothstep(-.12,.2,mid+.5*fine+.12*dips);
    let line = (1.-smoothstep(wide-soft,wide+soft,out+.8*fine))*whole;
    let clear = v.own.x*(1.-smoothstep(.3,.8,marks_at(v.p).a))*(1.-fog_on(v.p,near(v.p)));
    let foam = vec3(.93,.96,.94);
    let color = lit(foam*foam,vec3(0.,0.,1.),vec3(v.p,-1.28),v.clip.xy,.8,.03,1.);
    // None on dry sand.
    let wet = 1.-smoothstep(-1.5,0.,shore_at(v.p).inland);
    return vec4(color,.66*line*clear*wet);
}
