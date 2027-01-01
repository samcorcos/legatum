// The spray over a waterfall and the dust round what was just built, after light.wgsl: soft puffs that face the eye, each torn
// a little at its edge.
struct Puff {
    @builtin(position) clip: vec4f,
    @location(0) at: vec2f,
    @location(1) @interpolate(flat) own: vec2f,
}
// `foot`: its middle and how far out it goes. `own`: how much of it shows, and its luck.
@vertex fn spray(@builtin(vertex_index) i: u32, @location(0) foot: vec4f, @location(1) own: vec2f) -> Puff {
    let at = vec2(f32(i&1u),f32(i>>1u))*2.-1.;
    let right = normalize(vec3(board.view[0].x,board.view[1].x,board.view[2].x));
    let up = normalize(vec3(board.view[0].y,board.view[1].y,board.view[2].y));
    let p = foot.xyz+(right*at.x+up*at.y)*foot.w;
    var clip = board.view*vec4(p,1.);
    // As deep as a place a little nearer than its middle, all over: the rock behind it would cut it with a line.
    let near = board.view*vec4(foot.xyz+normalize(board.eye-foot.xyz)*foot.w*.8,1.);
    clip.z = near.z/near.w*clip.w;
    return Puff(clip,at,vec2(own.x*(1.-board.empire.y),own.y));
}
fn ragged(v: Puff) -> f32 {
    let own = v.own.y*40.;
    let q = v.at*2.3+own;
    return .22*sin(q.x*1.3+2.*sin(q.y*.9+own))+.16*sin(q.y*2.1+1.6*sin(q.x*1.7));
}
@fragment fn spray_color(v: Puff) -> @location(0) vec4f {
    let torn = ragged(v);
    let r = length(v.at);
    let body = smoothstep(1.,.05,r+torn*r);
    // Lit from above, blue-grey in its own shade.
    let color = mix(vec3(.70,.77,.79),vec3(.95,.96,.93),smoothstep(-.7,.6,v.at.y-.3*torn));
    return vec4(color,.34*v.own.x*body*smoothstep(1.,.85,r));
}
// Dry earth, thick enough where several puffs lie over each other to hide a wall.
@fragment fn dust_color(v: Puff) -> @location(0) vec4f {
    let torn = ragged(v);
    let r = length(v.at);
    let body = smoothstep(1.,.25,r+torn*r);
    let color = mix(vec3(.62,.54,.42),vec3(.80,.73,.60),smoothstep(-.8,.7,v.at.y-.3*torn));
    return vec4(color,.88*v.own.x*body*smoothstep(1.,.85,r));
}
