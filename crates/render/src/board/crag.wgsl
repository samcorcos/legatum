// The stone of the mountains, after ground.wgsl: its colour by climate, beds, scree at the foot and snow on top. It is painted
// with the ground (`land`) and costs a frame nothing.

// Noise laid on from the side where the ground is steep, and from above where it is not. From above alone, all of it would be
// drawn out into streaks down a steep face. `n` is the way the ground faces.
fn sided(p: vec2f, high: f32, n: vec3f, frequency: f32, scale: f32) -> f32 {
    var w = n*n*n*n;
    w.z *= .5;
    w /= w.x+w.y+w.z;
    var out = 0.;
    if w.x > .02 { out += w.x*grain(vec2(p.y+37.,1.15*high),frequency,scale); }
    if w.y > .02 { out += w.y*grain(vec2(p.x+91.,1.15*high),frequency,scale); }
    if w.z > .02 { out += w.z*grain(p,frequency,scale); }
    return out;
}

// One colour out of four, for plains, grassland, desert and tundra.
fn blended(b: vec4f, plains: vec3f, grass: vec3f, desert: vec3f, tundra: vec3f) -> vec3f {
    return b.x*plains+b.y*grass+b.z*desert+b.w*tundra;
}

// `lie` is the way the ground faces and its rock, `facing` how it stands to the sun, `stroke` the brush stroke here, and `b` the
// grounds round it. All of these change slowly from hex to hex, so that a range has one stone that drifts along it.
fn crag(p: vec2f, lie: vec4f, facing: f32, stroke: f32, b: vec4f, scale: f32) -> vec3f {
    let high = height_at(p);
    let steep = smoothstep(.5,1.3,length(lie.xy)/max(lie.z,.05));
    // The colour follows the form: pale on ribs and edges and toward the sun, dark and cool in the gullies. Noise only
    // roughens it, or the stone has patches like a dappled hide.
    let form = clamp(.42+.75*(facing-.62)+8.*standing(p),0.,1.);
    // Its own colour by climate: brown on dry plains and in green country, tawny in the desert, slate in the cold. They are near
    // enough to each other that a range which crosses from one to the next stays one range.
    // The board's light shades the faces that turn from the sun, so the dark paint is not much darker.
    let dark = blended(b,vec3(112.,103.,94.),vec3(110.,103.,94.),vec3(119.,103.,89.),vec3(103.,102.,101.));
    let own = blended(b,vec3(137.,122.,104.),vec3(135.,122.,104.),vec3(145.,124.,101.),vec3(127.,124.,117.));
    let pale = blended(b,vec3(170.,152.,129.),vec3(166.,152.,129.),vec3(178.,155.,127.),vec3(162.,158.,150.));
    var s = mix(mix(dark,own,smoothstep(0.,.5,form)),pale,smoothstep(.5,1.,form));
    // A little grit, too fine to make patches.
    s *= 1.+.2*sided(p,high,lie.xyz,1.9,scale);
    // A few long beds run across the faces, some pale and some dark, none as thick as the next.
    let bed = high+.3*dot(p,vec2(.8,-.6))+4.*grain(p,.03,scale);
    let beds = grain(vec2(bed,7.3),.19,3.*scale);
    let ledge = grain(vec2(bed,19.1),.45,3.*scale);
    s *= 1.+steep*(1.+.4*b.z)*(.12*smoothstep(.08,.16,beds)-.11*smoothstep(.10,.18,-beds)+.24*ledge);
    // Loose stone lies pale down the middle of the gullies, low on the slopes.
    let slide = smoothstep(.012,.035,-standing(p))*(1.-smoothstep(14.,26.,high))*smoothstep(.0,.2,grain(p,.06,scale));
    s = mix(s,pale,.35*slide);
    s *= mix(vec3(1.03,1.,.95),vec3(.98,1.,1.02),smoothstep(-.35,.35,grain(p+vec2(211.,97.),.0067,scale)));
    // Small low stones in the ground's own colour, where it runs out into the land.
    let rubble = (1.-smoothstep(.2,.46,lie.w))*(1.-.45*steep);
    if rubble > 0. {
        let stone = stones(p,scale);
        let bare = blended(b,vec3(166.,152.,120.),vec3(150.,146.,114.),vec3(188.,164.,128.),vec3(158.,161.,156.));
        let scree = bare*(1.+.25*grain(p,.5,scale)+.2*grain(p,1.4,scale))*(1.+stone.x*(.16*stone.y+.24*(stone.z-.5)));
        s = mix(s,scree,.85*rubble);
    }
    // Only the highest peaks carry snow, but in cold country it lies low, and in a desert there is next to none. It lies on
    // the ledges first, and longest in the gullies.
    let line = .70+.24*b.z-.18*b.w;
    let snow = smoothstep(line-.03,line+.04,lie.w+.03*stroke+.16*beds*steep-1.2*clamp(standing(p),-.05,.05));
    let w = mix(vec3(184.,187.,192.),vec3(234.,229.,218.),smoothstep(.25,.75,form));
    return mix(s,w,snow)/255.;
}
