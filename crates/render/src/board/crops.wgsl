// The wind over ripe crops, after wind.wgsl: the gust that crosses a wood goes on over the fields (`gust`).
// How much more light the crops give back at the strongest gust, as a share of the square root that the paint is stored in.
const STRAW = .1;
// The last number of the stored paint tells of water, and well clear of any it is nothing. There it tells of a farm's crops, up to this.
const CROP = .1;
// How far off the water a place lies: inland from the sea, then from a river. The shore's numbers tell a river up to 8 units off.
fn off_water(here: Shore) -> vec2f {
    let none = here.half_width <= 0. || here.inside < -7.9;
    return vec2(here.inland,select(from_river(here,half_river(here)),99.,none));
}
// Where the number tells of crops. Water and a beach's mark reach 3.6 inland, and 2 from a river on the coarsest page. Crops begin at 13
// and 6.8 (`far_from_water`). A frame reads up to 2.4 round a place while the gust shows (`CROPS` in wind.rs), so on neither side of
// this line does it ever mix the two. A farm's own edge keeps as far from the next hex (`farmed`).
fn dry(here: Shore) -> bool { return all(off_water(here) > vec2(8.,4.4)); }
// ---- painted once
fn far_from_water(here: Shore) -> f32 {
    let off = off_water(here);
    return smoothstep(13.,15.5,off.x)*smoothstep(6.8,7.2,off.y);
}
// Clear of a road, its banks and the dust beside it.
fn beside_road(at: vec2f, hex: vec4u, wonder: u32, pixel: f32) -> f32 {
    if (hex.w&63u) == 0u { return 1.; }
    let road = course(at,hex,wonder,0.,pixel);
    let edge = road.half_+max(1.5,1.1*pixel);
    return smoothstep(edge+1.,edge+3.,road.way-1.8*road.meets);
}
// How much of a gust a plot shows. Ploughed plots have the widest rows. Ripe corn is redder than it is green, and bends more than
// what is still green.
fn sways(crop: vec4f) -> f32 { return select(select(.45,1.,crop.r > crop.g),0.,crop.w > 2.); }
// ---- in every frame
// The light a gust adds to a place of a farm. It goes on to each colour alike, so that no field turns brighter in hue. `CROPS` in wind.rs
// says how far off to ask for frames.
fn in_the_wind(p: vec2f, hex: vec4u, crop: f32, zoom: f32) -> f32 {
    if board.seconds <= 0. || crop <= 0. || (hex.x&3u) != 2u || (hex.x&BURNT) != 0u { return 0.; }
    // It comes in streaks, with no straight front.
    let along = dot(p,WIND);
    let streak = grain(vec2(.2*along,dot(p,vec2(-WIND.y,WIND.x))),.16,zoom);
    return STRAW*crop*smoothstep(.65,1.1,zoom)*smoothstep(.3,1.,gust(p+40.*streak*WIND));
}
