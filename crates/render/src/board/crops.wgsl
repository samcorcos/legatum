// The wind over ripe crops, after wind.wgsl: the gust that crosses a wood goes on over the fields (`gust`).
// How much more light the crops give back at the strongest gust, as a share of the square root that the paint is stored in.
const STRAW = .1;
// How much paler a place of the ground is for the gust over it, from 0 between two of them. Ploughed plots, hedges, ditches, roads,
// yards and water (`wet`) take no part. `CROPS` in wind.rs says how far off to ask for frames.
fn in_the_wind(p: vec2f, n: Near, wet: f32, zoom: f32) -> f32 {
    let clear = smoothstep(.5,1.,zoom)*(1.-smoothstep(.03,.2,wet));
    if board.seconds <= 0. || clear <= 0. || (n.hex.x&3u) != 2u || (n.hex.x&BURNT) != 0u || !tilled(n.hex) { return 0.; }
    // Rows differ by 20 units at most, which is less than .21 of a gust. Between two gusts there is nothing to work out.
    if gust(p) < .09 { return 0.; }
    let plot = plot_at(p,zoom);
    let crop = CROPS[u32(plot.own.x*11.)];
    // Ploughed plots have the widest rows. Ripe corn is yellower than it is green, and bends more than what is still green.
    if crop.w > 2. { return 0.; }
    let ripe = select(.45,1.,crop.r > crop.g);
    let at = p-middle(n.at);
    var share = ripe*clear*smoothstep(1.4,3.2,plot.bank)*farm_cover(p,n.at,zoom);
    if share <= 0. { return 0.; }
    if (n.hex.w&63u) != 0u {
        let road = course(at,n.hex,n.hex.z>>4u,0.,1./zoom);
        share *= smoothstep(road.half_+1.,road.half_+3.,road.way-1.8*road.meets);
    }
    let yard = n.hex.w>>8u;
    if yard != 0u && (n.hex.w&TOWN) == 0u {
        let turn = (f32(yard&7u)-1.)*1.0471976;
        let q = vec2(cos(turn)*at.x+sin(turn)*at.y,cos(turn)*at.y-sin(turn)*at.x);
        share *= smoothstep(2.,5.,textureSampleLevel(yards,clamped,q/72.+.5,yard>>3u,0.).x*18.214-2.);
    }
    // Some rows give way a little before others, so the gust comes in along them and has no straight front.
    let way = rows_way(plot.own);
    let row = grain(vec2(dot(p,vec2(-way.y,way.x)),.08*dot(p,way)),.3,zoom);
    return STRAW*share*smoothstep(.3,1.,gust(p+40.*row*WIND));
}
