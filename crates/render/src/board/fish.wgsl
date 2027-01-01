// The fish on the water, after light.wgsl and ground_shared.wgsl. They are soft dark shapes under the surface: the lit water stays,
// and each only tints it. There is no line anywhere.

struct Fish {
    @builtin(position) clip: vec4f,
    @location(0) p: vec2f,
    // Along the fish, 0 in its middle, and across it, in its own lengths. From a ripple's middle, in units.
    @location(1) at: vec2f,
    @location(2) @interpolate(flat) own: vec4f,
    @location(3) @interpolate(flat) turned: vec2f,
}
// `own`: length, beat, how pale, and 1 for a ripple.
@vertex fn fish(@builtin(vertex_index) i: u32, @location(0) foot: vec2f, @location(1) turned: vec2f, @location(2) own: vec4f) -> Fish {
    let corner = vec2(f32(i&1u),f32(i>>1u))*2.-1.;
    let ripple = own.w > .5;
    let at = corner*select(vec2(.62,.34),vec2(1.),ripple);
    // How it is turned, and how much of it shows.
    let turn = turned.x;
    let c = cos(turn);
    let s = sin(turn);
    let p = foot+own.x*vec2(c*at.x-s*at.y,s*at.x+c*at.y);
    // Just clear of the water's own triangles, which lie at -1.4 (SEA in land.rs).
    return Fish(board.view*vec4(p,-1.28,1.),p,select(at,at*own.x,ripple),own,turned);
}

@fragment fn fish_color(v: Fish) -> @location(0) vec4f {
    // Borders, routes and rings on the water stay on top, and it goes into the fog of war with the water.
    let clear = (1.-board.empire.z)*v.turned.y*(1.-smoothstep(.3,.8,marks_at(v.p).a))*(1.-fog_on(v.p,near(v.p)));
    let pixel = max(fwidth(v.at.x),fwidth(v.at.y));
    if v.own.w > .5 {
        // Two low rings that spread and die away. The side toward the sun is a little paler and the other a little darker.
        let d = length(v.at);
        let out = v.own.x*(.25+.6*v.own.y);
        // Never thinner than the screen can show, and fainter as it widens.
        let line = max(vec2(.75,.6),vec2(.8*pixel));
        let faint = sqrt(vec2(.75,.6)/line)*vec2(1.,.6);
        // Not pow(), which gives no number for a base below 0 on some graphics chips.
        let off = vec2(d-out,d-.6*out)/line;
        let wave = dot(faint,exp(-off*off));
        let side = dot(v.at,normalize(board.sun.xy))/max(d,.01);
        let life = smoothstep(0.,.15,v.own.y)*(1.-v.own.y*v.own.y);
        let color = mix(vec3(.09,.22,.26),vec3(.62,.78,.77),smoothstep(-.5,.1,side));
        return vec4(color,.85*wave*life*clear*select(.5,.45+.55*side,side > -.05));
    }
    // The water bends the light a little.
    let shake = .012*sin(vec2(1.9,1.4)*v.p.yx+vec2(1.1,.8)*board.seconds);
    let u = v.at.x+shake.x;
    // A slow beat that runs from the shoulders to the tail.
    let back = .5-u;
    let side = v.at.y+shake.y-.085*back*back*sin(5.*u+v.own.y)-.012*sin(v.own.y);
    let b = clamp((u+.30)/.80,0.,1.);
    let body = .275*pow(b,.75)*pow(1.-b,.5);
    // The tail fans out behind the narrow wrist, notched in its middle.
    let t = clamp((-.20-u)/.28,0.,1.);
    let fan = select(0.,.018+.105*t*t,u < -.18);
    let ends = 1.-smoothstep(.40,.47,-u-.5*abs(side));
    let wide = max(body,fan*ends);
    let soft = max(.04,.8*pixel);
    let cover = smoothstep(-soft,soft,wide-abs(side))*step(.001,wide);
    // Dark along the back. The flank toward the sun has a dull gleam.
    let lit_side = dot(vec2(-sin(v.turned.x),cos(v.turned.x)),normalize(board.sun.xy))*sign(side);
    let flank = smoothstep(.25,.9,abs(side)/max(body,.02))*smoothstep(0.,.6,lit_side)*step(-.2,u);
    let dark = mix(vec3(.05,.15,.19),vec3(.12,.20,.19),v.own.z);
    let color = mix(dark,vec3(.44,.57,.54),.55*flank);
    return vec4(color,cover*clear*mix(.60,.46,v.own.z));
}
