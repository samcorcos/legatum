// The wind, before models.wgsl. It blows the way the sea's swell runs (`sea_at` in water.wgsl). Long gusts pass over the
// land, and each plant sways a little in its own time.
const WIND = vec2f(.966,-.259);
const PALE = .16;
// The gust over this place, from 0 between two of them to 1.
fn gust(foot: vec2f) -> f32 {
    let across = dot(foot,vec2(-WIND.y,WIND.x));
    return .5+.5*sin(.021*dot(foot,WIND)-.55*board.seconds+1.3*sin(.017*across+.11*board.seconds));
}
// How far the wind pushes what stands here, 1 for the strongest gust.
fn push(foot: vec2f) -> vec2f {
    let t = board.seconds;
    let along = dot(foot,WIND);
    let own = fract(sin(dot(floor(foot*4.),vec2(12.9898,78.233)))*43758.547);
    let now = gust(foot);
    let sway = sin(1.5*t-.07*along+2.6*own);
    let side = sin(1.15*t+6.28*own);
    return WIND*(.12+(.2+.68*now)*(.56+.44*sway))+vec2(-WIND.y,WIND.x)*.2*(.3+.7*now)*side;
}
// A corner of a plant, bent downwind the more the higher it stands. `give` is `wind::give`; nothing else has one.
fn blown(p: vec3f, foot: vec3f, give: vec4u) -> vec3f {
    if give.x == 0u { return p; }
    let up = clamp((p.z-foot.z)*8./f32(give.y),0.,1.);
    // The leaves tremble within the crown.
    let leaf = .16*up*sin(2.1*board.seconds+.8*p.x+.6*p.y+.5*p.z);
    return vec3(p.xy+(push(foot.xy)*up*up+leaf*WIND)*f32(give.x)/64.,p.z);
}
// A gust turns the leaves of a plant to their pale side: how much light it returns. This is what shows a gust crossing
// a wood from far off.
fn ruffled(foot: vec2f, give: vec4u) -> f32 {
    if give.x == 0u { return 1.; }
    return 1.+PALE*min(f32(give.x)/f32(give.y),1.)*(gust(foot)-.4);
}
