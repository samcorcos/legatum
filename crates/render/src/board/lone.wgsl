// The paint of a mountain with no other beside it that the seat knows of. This is the look mountains had before ranges, kept
// because the review panel did not accept the new one for a lone mountain. See lone.rs: their redesign replaces both files.

// How far from its middle its stone reaches at the most. The same as `REACH` in lone.rs.
const LONE_REACH = 50.;

// 1 on the foot of a mountain that stands alone, else 0. `t` is the hex here.
fn alone_at(p: vec2f, t: vec2i) -> f32 {
    var nearest = LONE_REACH;
    var alone = 0.;
    for (var k = 0; k < 9; k++) {
        let at = t+vec2(k%3-1,k/3-1);
        let hex = hex_at(at);
        let far = distance(p,middle(at));
        if (hex.z&3u) == PEAKS && far < nearest { nearest = far; alone = f32((hex.x&LONE) != 0u); }
    }
    return alone;
}

// The stone: warm beds of it, one over another and all tipped the same way, with rubble where it runs out into the grass, and
// snow on the highest. `q` is the middle of the brush stroke here and `b` the grounds round it.
fn lone_crag(p: vec2f, q: vec2f, lie: vec4f, shade: f32, stroke: f32, b: vec4f, scale: f32) -> vec3f {
    // Planes that face away from the sun are little darker in paint: the board's light shades them, and twice was black.
    var s = mix(vec3(128.,117.,103.),vec3(120.,109.,96.),smoothstep(.34,.42,shade));
    s = mix(s,vec3(156.,143.,124.),smoothstep(.6,.92,shade));
    s = mix(s,mix(vec3(134.,116.,97.),vec3(164.,145.,120.),smoothstep(.4,.9,shade)),.7*b.z);
    // Some beds are pale and some dark, and none is as thick as the next.
    let bed = height_at(p)+.16*dot(p,vec2(.8,-.6))+5.*grain(p,.03,scale)+1.2*grain(p,.21,scale);
    let steep = smoothstep(.5,1.3,length(lie.xy)/max(lie.z,.05));
    let beds = grain(vec2(bed,7.3),.23,3.*scale)+.55*grain(vec2(bed,31.7),.71,scale);
    s *= 1.+mix(.14,.34,steep)*beds;
    s *= mix(vec3(1.),vec3(1.05,1.,.93),clamp(.4+3.*grain(q,.05,scale),0.,1.));
    let rubble = (1.-smoothstep(.2,.46,lie.w))*(1.-.45*steep);
    if rubble > 0. {
        let stone = stones(p,scale);
        var scree = mix(vec3(158.,150.,130.),vec3(184.,162.,128.),b.z)*(1.+.25*grain(p,.5,scale)+.2*grain(p,1.4,scale));
        scree *= 1.+stone.x*(.16*stone.y+.24*(stone.z-.5));
        s = mix(s,scree,.85*rubble);
    }
    // In cold country the snow lies low, and in a desert there is next to none.
    let line = .79+.18*b.z-.23*b.w;
    let w = mix(mix(vec3(178.,179.,182.),vec3(207.,203.,192.),smoothstep(.40,.56,shade)),vec3(236.,228.,212.),smoothstep(.60,.80,shade));
    return mix(s,w,smoothstep(line-.03,line+.04,lie.w+.03*stroke))/255.;
}
