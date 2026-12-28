// The wind over ripe crops, after wind.wgsl: the gust that crosses a wood goes on over the fields (`gust`).
// How much more light the crops give back at the strongest gust, as a share of the square root that the paint is stored in.
const STRAW = .1;
// How much of the gust a place of a farm shows, by the hue of its stored paint. The rows only make a crop lighter or darker, so
// its green and its blue over its red tell it from the rest (`CROPS` in ground.wgsl): ripe corn is .92 to .94 and at most .66, green
// crops are up to 1.1 and .71 and show it less. Ploughed earth and yards have less green, banks and ditches more, and roads more blue.
// `farmed` mixes a green into watered crops, which is taken out again first, or their ploughed earth would pass for ripe.
fn crop_of(paint: vec3f, watered: bool) -> f32 {
    var own = paint;
    if watered { own = pow(max(pow(paint,vec3(1./1.1))/1.1-.3*vec3(128.,156.,96.)/255.,vec3(.01)),vec3(1.1)); }
    let hue = own.gb/own.r;
    return smoothstep(.885,.915,hue.x)*mix(1.,.45,smoothstep(.96,1.03,hue.x))*(1.-smoothstep(1.095,1.125,hue.x))
        *(1.-smoothstep(.71,.735,hue.y));
}
// The light a gust adds to a place of the ground, the same to each colour so that no field turns brighter in hue. `CROPS` in wind.rs
// says how far off to ask for frames.
fn in_the_wind(p: vec2f, n: Near, paint: vec4f, zoom: f32) -> f32 {
    let clear = smoothstep(.5,1.,zoom)*(1.-smoothstep(.03,.2,paint.a));
    if board.seconds <= 0. || clear <= 0. || (n.hex.x&3u) != 2u || (n.hex.x&BURNT) != 0u || !tilled(n.hex) { return 0.; }
    // It comes in streaks, with no straight front.
    let along = dot(p,WIND);
    let streak = grain(vec2(.2*along,dot(p,vec2(-WIND.y,WIND.x))),.16,zoom);
    let field = smoothstep(4.,9.,deep_in_farmland(p-middle(n.at),n.at));
    return STRAW*clear*field*crop_of(max(paint.rgb,vec3(.01)),((n.hex.z>>2u)&3u) == 2u)*smoothstep(.3,1.,gust(p+40.*streak*WIND))*dot(paint.rgb,vec3(.3,.6,.1));
}
