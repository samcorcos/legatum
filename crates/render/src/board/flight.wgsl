// The discs of turning propellers, after light.wgsl.
struct Disc {
    @builtin(position) clip: vec4f,
    @location(0) at: vec2f,
    // How much of it shows, which way its paint lies, whether its tips are pale.
    @location(1) @interpolate(flat) own: vec3f,
}
@vertex fn disc(@builtin(vertex_index) i: u32, @location(0) hub: vec4f, @location(1) spoke: vec4f, @location(2) other: vec4f) -> Disc {
    let at = (vec2(f32(i&1u),f32(i>>1u))*2.-1.)*1.04;
    let p = hub.xyz+spoke.xyz*at.x+other.xyz*at.y;
    return Disc(board.view*vec4(p,1.),at,vec3(hub.w,spoke.w,other.w));
}
@fragment fn disc_color(v: Disc) -> @location(0) vec4f {
    let r = length(v.at);
    // Never finer than a pixel, so that its rim is as soft far off as close up.
    let edge = max(fwidth(r),.04);
    let inside = 1.-smoothstep(1.-edge,1.+.5*edge,r);
    // Two faint broad sheens that go slowly round, as the eye makes them of real blades.
    let sheen = .5+.5*cos(2.*(atan2(v.at.y,v.at.x)-v.own.y));
    // Blades are close together at the hub and narrow at the tip.
    // An aeroplane's are seen edge on, against the ground far below, and need more to be seen at all.
    let thick = mix(vec2(.36,.2),vec2(.66,.44),v.own.z);
    let blades = mix(thick.x,thick.y,smoothstep(.1,1.,r))*mix(.75,1.25,sheen*smoothstep(.1,.4,r));
    let tip = v.own.z*smoothstep(.84-edge,.9,r);
    let color = mix(vec3(.045,.036,.03),vec3(.5,.36,.12),tip);
    return vec4(color,blades*inside*v.own.x);
}
