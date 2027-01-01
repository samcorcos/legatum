// The one light on the board, shared by the ground and everything that stands on it: a low sun in the west-south-west and
// an even sky, through the Khronos PBR Neutral tone curve. x runs east, y south, z up, in map units.
struct Board {
    view: mat4x4f, sun_view: mat4x4f, back: mat4x4f,
    eye: vec3f, seconds: f32,
    sun: vec3f, shadow_texel: f32,
    // One over the sun picture's width and height, then its depth, in map units. Then device pixels from eye to screen.
    reach: vec4f,
    // Where the page's marks lie: left, top, width and height. Nothing when the width is 0.
    marks: vec4f,
    // How far the map has gone over to the Empire map, each from 0 to 1: the land pressed flat, what stands on it sunk into
    // it, its paint given way to paper, and its units shrunk into their marks. All 0 on the map as it is.
    empire: vec4f,
    // Page pixels to a map unit in the middle of the view, or 0 if nothing shows more from close by. Then device pixels to one of
    // the page's.
    near: vec4f,
    // The balls round the pieces that tall towns make way for (windows.wgsl).
    windows: array<vec4f,64>,
}
@group(0) @binding(0) var<uniform> board: Board;
@group(0) @binding(1) var dark: texture_depth_2d;
@group(0) @binding(2) var dark_sampler: sampler_comparison;
// What casters.wgsl makes of `dark`.
@group(0) @binding(3) var near_by: texture_2d<f32>;
@group(0) @binding(4) var smooth_sampler: sampler;

fn dither(at: vec2f) -> f32 { return fract(52.9829189*fract(dot(at,vec2(.06711056,.00583715)))); }

// Half the sun's width: how much softer a shadow's edge grows with each unit from what casts it. Then the softest edge there
// is, and the texels of the sun's picture along a square of `near_by`.
const SUN_WIDTH = .0192;
const SOFTEST = 2.2;
const SQUARE = 8;

// How much of the sun a place gets. The edge of a shadow is softer the higher the thing that casts it.
// Flat land has no shadows.
fn sun_on(p: vec3f, n: vec3f, at: vec2f) -> f32 {
    if board.empire.x >= 1. { return 1.; }
    return mix(sunlight(p,n,at),1.,board.empire.x);
}
fn sunlight(p: vec3f, n: vec3f, at: vec2f) -> f32 {
    let nl = dot(n,board.sun);
    if nl <= 0. { return 0.; }
    let q = board.sun_view*vec4(p+n*board.shadow_texel*1.5,1.);
    let uv = q.xy*vec2(.5,-.5)+.5;
    if any(uv < vec2(0.)) || any(uv > vec2(1.)) || q.z > 1. { return 1.; }
    // The tallest and the lowest thing whose shadow could touch this place.
    let near = textureSampleLevel(near_by,smooth_sampler,uv,0.).xy-p.z;
    if near.x < .4 { return 1.; }
    if near.y > 4. { return 0.; }
    let wide = clamp(near.x/board.sun.z*SUN_WIDTH,board.shadow_texel*.9,SOFTEST);
    // The ground itself comes nearer to the sun this fast beside the place.
    let steep = min(sqrt(1.-nl*nl)/nl,3.);
    // Close reads overlap, and only wide ones have to be turned about.
    let turn = 6.2831853*dither(at)*smoothstep(2.5,6.,wide/board.shadow_texel);
    let inv_z = 1./board.reach.z;
    let base_z = q.z-(.1+steep*board.shadow_texel)*inv_z;
    let dz_dr = steep*wide*inv_z;
    let r_uv = wide*board.reach.xy;
    var dir = vec2(cos(turn),sin(turn));
    // Golden angle 2.3999632 rad: incremental rotation avoids 30 trig calls per fragment.
    const GA_C = -0.73736888;
    const GA_S = 0.67549029;
    var s = 0.;
    for (var i = 0; i < 16; i++) {
        let r = sqrt((f32(i)+.5)/16.);
        s += textureSampleCompareLevel(dark,dark_sampler,uv+dir*(r*r_uv),base_z-r*dz_dr);
        dir = vec2(dir.x*GA_C-dir.y*GA_S,dir.x*GA_S+dir.y*GA_C);
    }
    return s/16.;
}

// Khronos PBR Neutral, then the screen's own curve.
fn shown(c0: vec3f) -> vec3f {
    let x = min(c0.r,min(c0.g,c0.b));
    let c = max(c0-select(.04,x-6.25*x*x,x < .08),vec3(0.));
    let peak = max(c.r,max(c.g,c.b));
    var o = c;
    if peak > .76 {
        let top = 1.-.0576/(peak-.52);
        o = mix(vec3(top),c*top/peak,1./(.15*(peak-top)+1.));
    }
    return select(12.92*o,1.055*pow(max(o,vec3(.0001)),vec3(1./2.4))-.055,o > vec3(.0031308));
}

// A surface in this light, as the screen shows it. `open` is how much of the sky it sees.
fn lit(base: vec3f, n: vec3f, p: vec3f, at: vec2f, rough: f32, spec: f32, open: f32) -> vec3f {
    let v = normalize(board.eye-p);
    let l = board.sun;
    let h = normalize(v+l);
    let nl = max(dot(n,l),0.);
    let nv = max(dot(n,v),.02);
    let nh = max(dot(n,h),0.);
    let a2 = pow(rough,4.);
    let d = a2/(3.14159*pow(nh*nh*(a2-1.)+1.,2.));
    let k = (rough+1.)*(rough+1.)/8.;
    let vis = 1./(4.*(nl*(1.-k)+k)*(nv*(1.-k)+k));
    let f = spec+(1.-spec)*pow(1.-max(dot(h,v),0.),5.);
    let on = nl*sun_on(p,n,at);
    let s = vec3(1.178,1.036,.848)*on;
    // What faces down sees the land.
    let up = n.z*.5+.5;
    let bright = mix(vec3(.17,.165,.13),vec3(.372,.408,.456),up)*open;
    // In the shade the eye makes out more: the sunlit land lights it from below, and pale things light their own hollows.
    let grey = dot(base,vec3(.3,.6,.1));
    let sees = max(open,((open*(2.0404*grey-.3324)-4.7951*grey+.6417)*open+2.7552*grey+.6903)*open);
    // The sky is brighter on the sun's side, so a side in the shade still has a form.
    let side = mix(.72,1.1,smoothstep(-1.,.7,dot(n,l)));
    let sky = mix(mix(vec3(.56,.51,.45),vec3(.39,.42,.46),up)*sees*side,bright,on);
    let gloss = spec+(1.-spec)*.35*pow(1.-nv,5.);
    return shown(base*(sky+s)+s*3.14159*d*vis*f+sky*gloss*(1.-rough)*.8);
}

// Land last seen earlier, and what is remembered on it: its own colours still, but paler and quieter, under a paper wash as on
// the painted map.
fn washed(base: vec3f) -> vec3f {
    let c = sqrt(base);
    let grey = dot(c,vec3(.3,.59,.11));
    // Plain paper would turn dark woods grey, so over them it takes their colour.
    let paper = vec3(.76,.75,.68)*mix(vec3(1.),c/max(grey,.05),.33*(1.-smoothstep(.35,.62,grey)));
    let w = mix(mix(c,vec3(grey),.10),paper,.40);
    return w*w;
}
