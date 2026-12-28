// The wind over ripe crops, after wind.wgsl: the gust that crosses a wood goes on over the fields (`gust`).
// How much more light the crops give back at the strongest gust, as a share of the square root that the paint is stored in.
const STRAW = .1;
// How much of a gust each place shows, stored beside the paint and at half its size (crops.rs).
@group(3) @binding(0) var swaying: texture_2d_array<f32>;
// How much of a gust a plot shows. Ploughed plots have the widest rows. Ripe corn is redder than it is green, and bends more than
// what is still green.
fn sways(crop: vec4f) -> f32 { return select(select(.45,1.,crop.r > crop.g),0.,crop.w > 2.); }
// ---- painted once
@fragment fn paint_crops(v: Sheet) -> @location(0) vec4f {
    let p = on_page(v);
    let scale = v.part.w;
    let n = near(p);
    if !tilled(n.hex) || (n.hex.x&BURNT) != 0u { return vec4(0.); }
    let at = p-middle(n.at);
    // Clear of the yard and its track.
    var crop = 1.-smoothstep(.05,.3,worn(vec3(0.),p,at,n.hex.w,scale).a);
    // Clear of a road, its banks and the dust beside it.
    if (n.hex.w&63u) != 0u {
        let road = course(at,n.hex,n.hex.z>>4u,0.,1./scale);
        crop *= smoothstep(road.half_+2.5,road.half_+4.5,road.way-1.8*road.meets);
    }
    // Clear of a beach, and of a river's banks. The shore's numbers tell a river up to 8 units off.
    let here = shore_at(p);
    crop *= smoothstep(13.,15.5,here.inland);
    if here.half_width > 0. && here.inside > -7.9 { crop *= smoothstep(4.5,6.5,from_river(here,half_river(here))); }
    if crop > 0. { crop *= farmed(p,n.at,((n.hex.z>>2u)&3u) == 2u,scale).sways; }
    return vec4(crop,0.,0.,1.);
}
// ---- in every frame
// The light a gust adds to a place of a farm. It goes on to each colour alike, so that no field turns brighter in hue. `CROPS` in wind.rs
// says how far off to ask for frames.
fn in_the_wind(p: vec2f, dx: vec2f, dy: vec2f, hex: vec4u, zoom: f32) -> f32 {
    if board.seconds <= 0. || zoom <= .65 || !tilled(hex) || (hex.x&3u) != 2u || (hex.x&BURNT) != 0u { return 0.; }
    // It comes in streaks, with no straight front.
    let along = dot(p,WIND);
    let streak = grain(vec2(.2*along,dot(p,vec2(-WIND.y,WIND.x))),.16,zoom);
    let gust_ = smoothstep(.65,1.1,zoom)*smoothstep(.3,1.,gust(p+40.*streak*WIND));
    if gust_ <= 0. { return 0.; }
    let kept = kept_at(p,dx,dy);
    let whole = vec2f(textureDimensions(store).xy);
    return STRAW*gust_*textureSampleGrad(swaying,repeated,kept.at/whole,kept.layer,dx*kept.scale/whole,dy*kept.scale/whole).x;
}
