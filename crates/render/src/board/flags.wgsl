// The pennants over the towns, after light.wgsl, windows.wgsl and wind.wgsl: a pole and a long cloth that narrows to its end.
const POLE = 6.;
const LONG = 6.9;
// Half the height of the cloth at the pole and at its end.
const HOIST = 1.28;
const END = .27;
// Half as thick as the pole is.
const THICK = .135;

struct Flag {
    @builtin(position) clip: vec4f,
    @location(0) p: vec3f,
    @location(1) n: vec3f,
    // The owner's colour, then 1 in sight.
    @location(2) @interpolate(flat) color: vec4f,
    // How much of it shows, whether it is cloth, and the light on its folds.
    @location(3) own: vec3f,
    // Its town's windows.
    @location(4) @interpolate(flat) windows: vec2u,
}
// The middle of the cloth, `u` of the way along, from the top of its pole. `wind` is the push where the pole stands. Cloth that
// hangs still has none.
fn cloth(u: f32, foot: vec2f, wind: vec2f, live: bool) -> vec4f {
    let strong = clamp(dot(wind,WIND),0.,1.);
    // It never turns about its pole: the wind comes from one side.
    let way = normalize(WIND*(strong+.45)+(wind-WIND*dot(wind,WIND)));
    // A gust lifts it. Between two it sinks.
    let down = mix(.95,.16,smoothstep(.05,.8,strong));
    let own = fract(sin(dot(floor(foot*4.),vec2(12.9898,78.233)))*43758.547);
    // Waves run out along it, larger toward its end. Remembered cloth keeps its folds.
    let phase = 6.8*u-select(0.,2.7*board.seconds,live)+6.28*own;
    let wave = sin(phase);
    let flap = select(.15,.24+.39*strong,live)*u;
    let out = LONG*u*cos(down);
    return vec4(way*out+vec2(-way.y,way.x)*flap*wave,-LONG*u*sin(down)*(.55+.45*u)+.3*flap*wave,cos(phase)*min(3.*u,1.));
}
@vertex fn flag(@builtin(vertex_index) i: u32, @location(0) at: vec4f, @location(1) color: vec4f, @location(2) size: f32, @location(3) windows: vec2u) -> Flag {
    let foot = at.xyz;
    // It comes down with its town.
    let up = 1.-board.empire.y;
    let live = color.w > .5;
    var p: vec3f;
    var n: vec3f;
    var own = vec3(at.w*min(4.*up,1.),0.,0.);
    if i < 5u {
        // The pole faces the eye, and is never thinner than a pixel: it pales instead.
        let k = min(i,3u);
        let to = normalize(vec2(board.eye.xy-foot.xy)+vec2(.001,0.));
        let far = (board.view*vec4(foot,1.)).w;
        let pixel = .5*far/board.reach.w;
        let wide = max(THICK,pixel);
        own.x *= THICK/wide;
        n = vec3(to,0.);
        p = foot+vec3(vec2(-to.y,to.x)*wide*(f32(k&1u)*2.-1.),mix(-.3,POLE*size,f32(k>>1u)));
    } else {
        let k = max(i,6u)-6u;
        let u = f32(k>>1u)/7.;
        let half_high = mix(HOIST,END,u);
        let wind = select(vec2(0.),push(foot.xy),live);
        let middle = cloth(u,foot.xy,wind,live);
        let along = cloth(u+.02,foot.xy,wind,live)-middle;
        p = foot+size*(vec3(0.,0.,POLE-HOIST-.08+half_high*(1.-f32(k&1u)*2.))+middle.xyz);
        n = normalize(cross(along.xyz,vec3(0.,0.,1.)));
        n *= select(-1.,1.,dot(n,board.eye-p) > 0.);
        own.y = 1.;
        own.z = middle.w;
    }
    p.z = foot.z+(p.z-foot.z)*up;
    return Flag(board.view*vec4(p,1.),p,n,color,own,windows);
}
@fragment fn flag_color(v: Flag) -> @location(0) vec4f {
    // Dyed wool, not paint: a little greyer than the colour on the page.
    let dye = pow(v.color.rgb,vec3(2.2));
    let wool = mix(vec3(dot(dye,vec3(.3,.6,.1))),dye,.92)*1.1;
    var c = mix(vec3(.13,.095,.065),wool*(1.+.24*v.own.z),v.own.y);
    // Remembered cloth pales less than its town, or a yellow one is lost on the ground.
    if v.color.w < .5 { c = mix(.85*c,washed(c),.4); }
    // Thin cloth takes some of the sky from above, whichever way it faces.
    let n = normalize(normalize(v.n)+vec3(0.,0.,.45*v.own.y));
    return vec4(lit(c,n,v.p,v.clip.xy,.9,.03,1.),v.own.x*(1.-window(v.p,v.p.z-100.,v.windows)));
}
