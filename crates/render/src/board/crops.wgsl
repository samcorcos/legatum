// The wind over ripe crops, after wind.wgsl: the gust that crosses a wood goes on over the fields (`gust`).
// How much more light the crops give back at the strongest gust, as a share of the square root that the paint is stored in.
const STRAW = .1;
// How much of a gust each place shows, stored beside the paint and at half its size (crops.rs).
@group(3) @binding(0) var swaying: texture_2d_array<f32>;
// ---- painted once
// The same plot keeps its stage and its response to wind across hexes and page scales.
// Width is the fraction of a row covered by plants or by the turned ridge of soil.
struct Crop { tint: vec3f, pitch: f32, width: f32, sway: f32 }
// Two plain tables: a table of Crop makes Apple's compiler refuse the whole shader (issue 4745).
// Tint and pitch, then width and sway.
const TINTS = array<vec4f,11>(
    vec4(126.,168.,86.,2.4),  // seedlings
    vec4(208.,181.,107.,1.9),  // ripe barley
    vec4(145.,170.,94.,2.7),
    vec4(193.,168.,106.,2.2),
    vec4(128.,155.,91.,2.1),  // green grain
    vec4(208.,190.,130.,1.8),
    vec4(148.,167.,100.,2.3),
    vec4(159.,124.,87.,2.4),  // turned earth
    vec4(199.,179.,116.,2.1),
    vec4(138.,159.,99.,2.5),
    vec4(212.,187.,114.,2.25)  // short stubble
);
const ROWS = array<vec4f,11>(
    vec4(.46,.25,0.,0.),
    vec4(.84,1.,0.,0.),
    vec4(.76,.45,0.,0.),
    vec4(.76,1.,0.,0.),
    vec4(.81,.45,0.,0.),
    vec4(.88,1.,0.,0.),
    vec4(.7,.45,0.,0.),
    vec4(.52,0.,0.,0.),
    vec4(.8,1.,0.,0.),
    vec4(.57,.45,0.,0.),
    vec4(.59,0.,0.,0.)
);
fn crop_at(i: u32) -> Crop { return Crop(TINTS[i].xyz,TINTS[i].w,ROWS[i].x,ROWS[i].y); }

// Paint into the ground pages once. A row has a broken crown, a lit shoulder and a narrow shadow
// on the soil below. Where the texels cannot resolve that profile, show its average cover.
fn planted(p: vec2f, across: f32, side: vec2f, crop: Crop, bank: f32, room: f32, watered: bool, scale: f32) -> vec3f {
    let clump = grain(p,.23,scale);
    let tips = grain(p,1.65,scale);
    let row = (across+.42*clump+.23*tips)/crop.pitch;
    let phase = fract(.5+row)-.5;
    let detail = smoothstep(1.2,3.2,scale);
    let width = (crop.width+.18*clump)*mix(.48,1.,smoothstep(.8,5.6,room+3.*clump));
    let ridge = 1.-smoothstep(.18*width,.55*width+.07,abs(phase)-.13*tips);
    let cover = mix(width,ridge,detail);
    let lit = dot(side,board.sun.xy)*phase;
    let height = .55+.6*crop.sway;
    let soil = mix(vec3(146.,123.,91.),crop.tint,.44*crop.sway);
    let shade = 1.-height*detail*.22*smoothstep(.04,.26,-lit);
    let crown = crop.tint*(1.+height*detail*(.95*lit+.34*tips));
    var field = mix(soil*shade,crown,cover);
    // At play scale show pairs of rows. Fade them too before they can shimmer.
    let broad = (1.-detail)*smoothstep(2.,4.,2.*crop.pitch*scale);
    field *= 1.+.14*broad*cos(3.1415927*row);
    if watered { field = mix(field,field*vec3(.88,1.01,.92),.25+.45*crop.sway); }

    // The plough turns before the bank. Grass gives way to worn earth along the path.
    // In watered country the channel shows through gaps in the rushes.
    let verge = bank+.85*tips+.9*clump;
    let wear = smoothstep(-.24,.23,clump+.35*tips);
    var edge = mix(vec3(117.,136.,82.),vec3(179.,154.,106.),wear);
    let inside = smoothstep(1.2,6.,room);
    let bank_line = inside*(1.-smoothstep(.15,1.9,verge));
    edge = mix(edge,vec3(77.,94.,55.),.84*bank_line);
    if watered {
        let water = mix(vec3(81.,97.,73.),vec3(106.,130.,112.),wear);
        let channel = smoothstep(.01,.21,grain(p,.095,scale));
        edge = mix(edge,water,channel*inside*(1.-smoothstep(.12,1.1,verge)));
    }
    let headland = smoothstep(.7,2.7,verge)*smoothstep(.4,3.8,room);
    let c = mix(edge,field,headland);
    let shadow = inside*smoothstep(.4,1.3,verge)*(1.-smoothstep(1.3,2.4,verge));
    return c*(1.+.21*clump+.22*tips-.13*shadow)/255.;
}

// How clear a place is of all that lies over a farm's plots: the yard and its track, which cover `trodden` of it, a road with its banks
// and the dust beside it, a beach, and a river's banks. The shore's numbers tell a river up to 8 units off.
fn clear_of(p: vec2f, n: Near, trodden: f32, here: Shore, scale: f32) -> f32 {
    var clear = (1.-smoothstep(.05,.3,trodden))*smoothstep(13.,15.5,here.inland);
    if clear > 0. && (n.hex.w&63u) != 0u {
        let road = course(p-middle(n.at),n.hex,wonder_of(n.hex),0.,1./scale,from_walls(p-middle(n.at),n.hex));
        // Keep the gust off the whole dusty bank (1.5 + 3.2 in roaded), then fade it in over two units.
        clear *= smoothstep(road.half_+4.7,road.half_+6.7,road.way);
    }
    if here.half_width > 0. && here.inside > -7.9 { clear *= smoothstep(4.5,6.5,from_river(here,half_river(here))); }
    return clear;
}
// A page with its mask.
struct Two { @location(0) paint: vec4f, @location(1) sways: vec4f }
@fragment fn paint_page_and_crops(v: Sheet) -> Two {
    let page = page_paint(v);
    return Two(page.paint,vec4(page.sways,0.,0.,1.));
}
// ---- in every frame
// The light a gust adds to a place of a farm. It goes on to each colour alike, so that no field turns brighter in hue. `CROPS` in wind.rs
// says how far off to ask for frames.
fn in_the_wind(p: vec2f, kept: Kept, dx: vec2f, dy: vec2f, hex: vec4u, zoom: f32) -> f32 {
    if board.seconds <= 0. || zoom <= .65 || !tilled(hex) || (hex.x&3u) != 2u || (hex.x&BURNT) != 0u { return 0.; }
    // It comes in streaks, with no straight front.
    let along = dot(p,WIND);
    let streak = grain(vec2(.2*along,dot(p,vec2(-WIND.y,WIND.x))),.16,zoom);
    let gust_ = smoothstep(.65,1.1,zoom)*smoothstep(.3,1.,gust(p+40.*streak*WIND));
    if gust_ <= 0. { return 0.; }
    let whole = vec2f(textureDimensions(store).xy);
    return STRAW*gust_*textureSampleGrad(swaying,repeated,kept.at/whole,kept.layer,dx*kept.scale/whole,dy*kept.scale/whole).x;
}
