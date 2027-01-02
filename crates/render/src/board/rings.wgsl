// The ring of light on the ground round a unit, after light.wgsl and ground_shared.wgsl: a thin bright line in the owner's
// colour with a soft glow inside it. It is light, not a thing: it follows the land, takes no shade and casts none.
@group(1) @binding(0) var heights: texture_2d<f32>;
// `land::MARGIN`.
const MARGIN = 48.;
const ROUND = 64u;
const ACROSS_IT = 6u;
// How far out it is drawn, as a share of its radius: room for the light outside the line.
const REACH = 1.22;
// `rings::AO_OFFSET`: radii below -AO_OFFSET encode per-soldier ground contact AO discs.
const AO_OFFSET = 500.;

struct Ring {
    @builtin(position) clip: vec4f,
    @location(0) p: vec2f,
    // From its middle, in units.
    @location(1) at: vec2f,
    // Its encoded radius, and how much of it shows.
    @location(2) @interpolate(flat) own: vec2f,
    @location(3) @interpolate(flat) color: vec3f,
}
// `foot`: its middle, its radius (positive = standard ring, (-AO_OFFSET, 0) = subtle translucent squad ring,
// <= -AO_OFFSET = tight per-soldier ground contact AO disc with radius -(foot.z + AO_OFFSET)), and the least height it lies at.
@vertex fn ring(@builtin(vertex_index) i: u32, @location(0) foot: vec4f, @location(1) color: vec4f) -> Ring {
    let cell = i/6u;
    var corners = array<vec2u,6>(vec2(0u,0u),vec2(1u,0u),vec2(0u,1u),vec2(0u,1u),vec2(1u,0u),vec2(1u,1u));
    let c = vec2(cell%ROUND,cell/ROUND)+corners[i%6u];
    let a = 6.2831853*f32(c.x%ROUND)/f32(ROUND);
    let is_ao = foot.z <= -AO_OFFSET;
    let radius = select(abs(foot.z), -(foot.z + AO_OFFSET), is_ao);
    let reach = select(REACH, 1.0, is_ao);
    let at = vec2(cos(a),sin(a))*radius*reach*f32(c.y)/f32(ACROSS_IT);
    let p = foot.xy+at;
    let ground = textureSampleLevel(heights,clamped,(p+MARGIN)/vec2f(textureDimensions(heights)),0.).x;
    let lift = select(.12, .05, is_ao);
    let bias = select(1.1, .35, is_ao);
    let w = vec3(p,max(ground,foot.w)+lift);
    var clip = board.view*vec4(w,1.);
    // The drawn ground is made of triangles and may lie a little over its true height, so the ring counts as nearer to the
    // eye than it is. Nothing moves on the screen.
    let nearer = board.view*vec4(w+bias*normalize(board.eye-w),1.);
    clip.z = nearer.z/nearer.w*clip.w;
    return Ring(clip,p,at,vec2(foot.z,color.w),color.rgb);
}
@fragment fn ring_color(v: Ring) -> @location(0) vec4f {
    // Derivatives must be evaluated in uniform control flow for Dawn/Tint WebGPU compliance.
    let far = length(v.at);
    let pixel = max(fwidth(v.p.x),fwidth(v.p.y));
    // Per-soldier tight ground contact AO shadow (same instanced draw call as rings).
    if v.own.x <= -AO_OFFSET {
        let radius = -(v.own.x + AO_OFFSET);
        let within = far / max(radius, .001);
        let core = exp(-3.0 * within * within);
        let fade = 1. - smoothstep(.58, 1., within);
        let a = .62 * core * fade * v.own.y;
        return vec4(vec3(.045, .038, .03), a);
    }
    let subtle = v.own.x < 0.;
    let radius = abs(v.own.x);
    // The owner's colour, a little richer than in print: it has to be told from the land under it.
    let grey = dot(v.color,vec3(.3,.59,.11));
    let own = clamp(mix(vec3(grey),v.color,1.3)*1.06,vec3(0.),vec3(1.));
    if subtle {
        // Variant D: thinner, quieter translucent squad ring so the natural terrain and foot shadows read clearly.
        let wide = max(.62, 1.05*pixel);
        let soft = .2+.5*pixel;
        let out = far-radius;
        let line = 1.-smoothstep(wide-soft,wide+soft,abs(out));
        let thin = max(.22,.42*pixel);
        let pale = .45*(1.-smoothstep(thin,thin+soft,abs(out+wide+thin)));
        let edge = .42*(1.-smoothstep(0.,1.+pixel,out-wide))*step(0.,out);
        let within = far/radius;
        let glow = select(.24*exp(-out/(.08*radius)),.03+.15*pow(clamp(within,0.,1.),5.),within < 1.);
        var c = own*glow;
        var a = glow;
        c = c*(1.-edge)+own*.12*edge;
        a = a*(1.-edge)+edge;
        c = c*(1.-pale)+mix(own,vec3(1.,.98,.92),.8)*pale;
        a = a*(1.-pale)+pale;
        c = c*(1.-line)+own*line;
        a = a*(1.-line)+line;
        return vec4(c/max(a,.001),a*v.own.y*.82*(1.-smoothstep(1.08,REACH,within)));
    }
    // Never thinner than the screen can show.
    let wide = max(.95,1.35*pixel);
    let soft = .2+.5*pixel;
    let out = far-radius;
    let line = 1.-smoothstep(wide-soft,wide+soft,abs(out));
    // A pale thread just inside it, which makes it look lit and parts brown and grey from the land.
    let thin = max(.3,.5*pixel);
    let pale = .8*(1.-smoothstep(thin,thin+soft,abs(out+wide+thin)));
    // A dark edge outside keeps it clear of pale sand and snow.
    let edge = .5*(1.-smoothstep(0.,1.+pixel,out-wide))*step(0.,out);
    // The light it throws on the ground: most by the line, less under the feet, and a breath outside.
    let within = far/radius;
    let glow = select(.4*exp(-out/(.09*radius)),.16+.34*pow(clamp(within,0.,1.),4.),within < 1.);
    // Laid over each other: the glow, the dark edge, the pale thread, then the line.
    var c = own*glow;
    var a = glow;
    c = c*(1.-edge)+own*.12*edge;
    a = a*(1.-edge)+edge;
    c = c*(1.-pale)+mix(own,vec3(1.,.98,.92),.8)*pale;
    a = a*(1.-pale)+pale;
    c = c*(1.-line)+own*line;
    a = a*(1.-line)+line;
    // Whoever sees the unit sees its whole ring, at the edge of the fog of war too.
    return vec4(c/max(a,.001),a*v.own.y*(1.-smoothstep(1.1,REACH,within)));
}
