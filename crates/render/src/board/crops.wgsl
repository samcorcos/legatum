// The wind over ripe crops, after wind.wgsl: the gust that crosses a wood goes on over the fields (`gust`).
// How much more light the crops give back at the strongest gust, as a share of the square root that the paint is stored in.
const STRAW = .1;
// How much of a gust each place shows, stored beside the paint and at half its size (crops.rs).
@group(3) @binding(0) var swaying: texture_2d_array<f32>;
// How much of a gust a plot shows. Ploughed plots have the widest rows. Ripe corn is redder than it is green, and bends more than
// what is still green.
fn sways(crop: vec4f) -> f32 { return select(select(.45,1.,crop.r > crop.g),0.,crop.w > 2.); }
// ---- painted once
// How clear a place is of all that lies over a farm's plots: the yard and its track, which cover `trodden` of it, a road with its banks
// and the dust beside it, a beach, and a river's banks. The shore's numbers tell a river up to 8 units off.
fn clear_of(p: vec2f, n: Near, trodden: f32, here: Shore, scale: f32) -> f32 {
    var clear = (1.-smoothstep(.05,.3,trodden))*smoothstep(13.,15.5,here.inland);
    if clear > 0. && (n.hex.w&63u) != 0u {
        let road = course(p-middle(n.at),n.hex,wonder_of(n.hex),0.,1./scale,from_walls(p-middle(n.at),n.hex));
        clear *= smoothstep(road.half_+2.5,road.half_+4.5,road.way-1.8*road.meets);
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
