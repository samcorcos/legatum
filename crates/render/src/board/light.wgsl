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
    return lit_sun(base,n,p,sun_on(p,n,at),rough,spec,open);
}

fn lit_sun(base: vec3f, n: vec3f, p: vec3f, shadow: f32, rough: f32, spec: f32, open: f32) -> vec3f {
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
    let on = nl*shadow;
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

// True metallic PBR with normal-mapped micro-relief (`n` on geometric `flat_n`), analytic sky/horizon/ground IBL,
// gentle diffuse wrap on non-metals, and a restrained grazing Fresnel rim for silhouette separation.
fn lit_pbr(base: vec3f, flat_n: vec3f, n: vec3f, p: vec3f, at: vec2f, rough: f32, metal: f32, open: f32) -> vec3f {
    return lit_pbr_sun(base,flat_n,n,p,sun_on(p,flat_n,at),rough,metal,open);
}

fn lit_pbr_sun(base: vec3f, flat_n: vec3f, n: vec3f, p: vec3f, shadow_raw: f32, rough: f32, metal: f32, open: f32) -> vec3f {
    let r = clamp(rough,.08,.98);
    let m = clamp(metal,0.,1.);
    let v = normalize(board.eye-p);
    let l = board.sun;
    let h = normalize(v+l);
    let flat_nl = dot(flat_n,l);
    let nl_raw = dot(n,l);
    let nl = max(nl_raw,0.);
    let nv = max(dot(n,v),.02);
    let nh = max(dot(n,h),0.);
    let hv = max(dot(h,v),0.);
    let a2 = r*r*r*r;
    let denom = nh*nh*(a2-1.)+1.;
    let d = a2/(3.14159*denom*denom);
    let k = (r+1.)*(r+1.)/8.;
    let vis = 1./(4.*(nl*(1.-k)+k)*(nv*(1.-k)+k));
    let f0 = mix(vec3(.04),base,m);
    let f = f0+(1.-f0)*pow(1.-hv,5.);
    // Cast shadows use the geometric normal so normal-map tilts do not self-shadow, faded smoothly across flat_nl -> 0
    // so neither normal-map bumps nor non-metal wrap step where sunlight() cuts off at dot(flat_n, sun) <= 0.
    let shadow = shadow_raw*smoothstep(0.,.08,flat_nl);
    let on = nl*shadow;
    let sun_col = vec3(1.178,1.036,.848);
    let s_spec = sun_col*on;
    // Gentle diffuse wrap on non-metals (cloth, leather, skin), gated smoothly as flat_nl approaches the terminator.
    let wrap_amt = .35*(1.-m)*smoothstep(0.,.28,flat_nl);
    let nl_diff = mix(nl,max((nl_raw+.18)/1.18,0.),wrap_amt);
    let s_diff = sun_col*(nl_diff*shadow);
    // Board-matched hemisphere ambient irradiance.
    let up = n.z*.5+.5;
    let bright = mix(vec3(.17,.165,.13),vec3(.372,.408,.456),up)*open;
    let grey = dot(base,vec3(.3,.6,.1));
    let sees = max(open,((open*(2.0404*grey-.3324)-4.7951*grey+.6417)*open+2.7552*grey+.6903)*open);
    let side = mix(.72,1.1,smoothstep(-1.,.7,nl_raw));
    let sky = mix(mix(vec3(.56,.51,.45),vec3(.39,.42,.46),up)*sees*side,bright,on);
    let diffuse = base*(1.-m)*(sky+s_diff);
    let direct_spec = s_spec*3.14159*d*vis*f;
    // Analytic environment reflection along reflect(-v, n): warm sunlit tabletop bounce below, bright warm horizon band,
    // desaturated pale zenith sky with a subtle sun-azimuth gradient, and broad sun/anti-sun sky lobes so vertical
    // bronze and steel stay bright from overhead without turning flat aluminum ice-blue or clipping glossy steel.
    let refl = reflect(-v,n);
    let soft = .08+.65*r;
    let ground_env = mix(vec3(.52,.47,.36),vec3(.78,.70,.55),smoothstep(-1.,0.,refl.z));
    let rxy = length(refl.xy);
    let az = (dot(refl.xy,l.xy)/(max(rxy,1e-4)*max(length(l.xy),1e-4)))*smoothstep(0.,.2,rxy);
    let sky_base = mix(vec3(1.06,1.00,.88),vec3(.72,.74,.78),smoothstep(.04,.75+.25*r,max(refl.z,0.)));
    let sky_dome = sky_base*(1.+.14*az*smoothstep(0.,.25,refl.z));
    var env = mix(ground_env,sky_dome,smoothstep(-soft,soft,refl.z));
    let sun_glow = pow(max(dot(refl,l),0.),mix(10.,2.,r))*mix(.52,.16,r)*(.35+.65*shadow);
    let fill_glow = pow(max(dot(refl,-l),0.),mix(4.,1.5,r))*.22;
    env += sun_col*sun_glow+vec3(.70,.74,.80)*fill_glow;
    let smooth_ = 1.-r;
    let smooth2 = smooth_*smooth_;
    let fresnel_v = pow(1.-nv,5.);
    // Multi-scattering energy boost for brushed/hammered metals keeps bronze and steel rich rather than dark olive.
    let f_metal = (f0+(max(vec3(smooth_),f0)-f0)*fresnel_v)*(1.+f0*r*.85);
    // Rough dielectrics lose grazing IBL rapidly via microfacet masking, preventing chalky sheen on wood/cloth/hair.
    let f_diel = vec3(.04+.28*smooth2*fresnel_v)*(smooth2*.65);
    let spec_ao = clamp(pow(nv+open,exp2(-16.*r-1.))-1.+open,.30,1.);
    let env_spec = env*mix(f_diel,f_metal*1.10,m)*spec_ao+base*sky*(.19*m);
    // Subtle sun/sky-tinted grazing rim tinted by albedo so dark hair/leather never wash out to grey.
    let rim_mask = pow(1.-nv,4.)*smoothstep(-.2,.55,flat_n.z)*open*(1.-.6*m);
    let rim_col = mix(vec3(.48,.56,.68),vec3(1.08,.95,.78),smoothstep(-.2,.7,nl_raw));
    let rim = rim_col*(base*.65+vec3(.025))*rim_mask*(.09+.06*smooth_);
    return shown(diffuse+direct_spec+env_spec+rim);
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
