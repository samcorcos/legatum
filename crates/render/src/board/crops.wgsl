// The wind over ripe crops, after wind.wgsl: the gust that crosses a wood goes on over the fields (`gust`).
// How much more light the crops give back at the strongest gust, as a share of the square root that the paint is stored in.
const STRAW = .1;
// A farm's stored paint has no water, so its last number tells of crops between these two. The marks of a beach (`painted`) are lower,
// and what is higher is water.
const CROP = vec2f(.025,.1);
// ---- painted once
// How much of a gust a plot shows. Ploughed plots have the widest rows. Ripe corn is redder than it is green, and bends more than
// what is still green.
fn sways(crop: vec4f) -> f32 { return select(select(.45,1.,crop.r > crop.g),0.,crop.w > 2.); }
fn sow(share: f32) -> f32 { return select(0.,mix(CROP.x,CROP.y,share),share > 0.); }
// ---- in every frame
// What that number tells of a farm: how much of a gust it shows, and how much of it is water.
fn sown(a: f32) -> f32 { return clamp((a-CROP.x)/(CROP.y-CROP.x),0.,1.)*(1.-smoothstep(CROP.y,.16,a)); }
// Round each plot the paint passes from the one to nothing, through a beach's mark. Only by the shore is it one.
fn wet_of(a: f32, p: vec2f) -> f32 {
    if a > CROP.x { return a*smoothstep(CROP.y,.2,a); }
    if a <= .004 || shore_at(p).inland > 4. { return 0.; }
    return a;
}
// The light a gust adds to a place of a farm. It goes on to each colour alike, so that no field turns brighter in hue. `CROPS` in wind.rs
// says how far off to ask for frames.
fn in_the_wind(p: vec2f, hex: vec4u, crop: f32, zoom: f32) -> f32 {
    if board.seconds <= 0. || crop <= 0. || (hex.x&3u) != 2u || (hex.x&BURNT) != 0u { return 0.; }
    // It comes in streaks, with no straight front.
    let along = dot(p,WIND);
    let streak = grain(vec2(.2*along,dot(p,vec2(-WIND.y,WIND.x))),.16,zoom);
    return STRAW*crop*smoothstep(.5,1.,zoom)*smoothstep(.3,1.,gust(p+40.*streak*WIND));
}
