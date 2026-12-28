// The foam round a boat, after light.wgsl, ground.wgsl and water.wgsl: a thin broken line where its stone meets the water. It
// widens on the side that dips and draws off the side that lifts.
struct Lap {
    @builtin(position) clip: vec4f,
    @location(0) p: vec2f,
    // From the boat's middle, in units.
    @location(1) at: vec2f,
    @location(2) @interpolate(flat) own: vec4f,
}
// `foot`: its middle, how far out its stone reaches, and how much shows. `tip`: how the stone tips (`Stand::tip`).
@vertex fn lap(@builtin(vertex_index) i: u32, @location(0) foot: vec4f, @location(1) tip: vec2f) -> Lap {
    let at = (vec2(f32(i&1u),f32(i>>1u))*2.-1.)*(foot.z+5.);
    // Just clear of the water's own triangles, as the fish are.
    return Lap(board.view*vec4(foot.xy+at,-1.28,1.),foot.xy+at,at,vec4(foot.zw,tip));
}
@fragment fn lap_color(v: Lap) -> @location(0) vec4f {
    let pixel = max(fwidth(v.p.x),fwidth(v.p.y));
    let zoom = 1./pixel;
    let far = length(v.at);
    let out = far-v.own.x;
    // How far this side of the stone has gone down, from about -1 to 1.
    let dips = -dot(v.own.zw,v.at/max(far,.01))*v.own.x;
    let drift = vec2(.35,.2)*board.seconds;
    let mid = grain(v.p+drift,.13,zoom);
    let fine = grain(v.p-.6*drift,.55,zoom);
    let wide = max(1.1+.9*dips+1.6*mid,0.);
    let soft = .35+.6*pixel;
    let whole = smoothstep(-.12,.2,mid+.5*fine+.12*dips);
    let line = (1.-smoothstep(wide-soft,wide+soft,out+.8*fine))*whole;
    // A thread of it is left farther out as the side comes up again.
    let thread = (1.-smoothstep(.25,.5+.6*pixel,abs(out-2.6+.9*dips-1.2*mid)))*smoothstep(.02,.26,fine-.3*mid);
    let clear = v.own.y*(1.-smoothstep(.3,.8,marks_at(v.p).a))*(1.-fog_on(v.p,near(v.p)));
    let foam = vec3(.93,.96,.94);
    let color = lit(foam*foam,vec3(0.,0.,1.),vec3(v.p,-1.28),v.clip.xy,.8,.03,1.);
    // None on dry sand.
    let wet = 1.-smoothstep(-1.5,0.,shore_at(v.p).inland);
    return vec4(color,.7*max(line,.5*thread)*clear*wet);
}
