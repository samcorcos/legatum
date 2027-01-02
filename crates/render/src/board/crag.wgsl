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

// A scanned cliff (`tools/art/tabletop/cliff.py`) laid on the high ranges from the sides, and from above where the ground is
// level. `scanned` gives how much its breaks add to the sun here, how far its stone stands out, how much more it faces up, and
// its own light and dark. It covers so much of the map (`SIZE` in cliff.rs, which shapes the land by it).
const CLIFF = 90.;
fn cliff_at(hill: bool, at: vec2f, x: vec2f, y: vec2f) -> vec4f {
    var v: vec4f;
    if hill {
        // The hill tile covers half the width. Skew it so a long straight
        // face cuts across different blocks as it goes.
        let skew = mat2x2f(1.,.27,0.,1.)*(2./CLIFF);
        v = textureSampleGrad(hill_stone,repeated,skew*at,skew*x,skew*y);
    } else {
        v = textureSampleGrad(cliff,repeated,at/CLIFF,x/CLIFF,y/CLIFF);
    }
    return vec4(2.*v.xy-1.,v.z,2.*v.w-1.);
}
fn scanned(hill: bool, p: vec2f, high: f32, n: vec3f, scale: f32) -> vec4f {
    var w = n*n*n*n;
    w.z *= .25;
    w /= w.x+w.y+w.z;
    // How fast the height changes across a texel. The pages lie flat, so a texel covers more of a steep face.
    let rise = -n.xy/max(n.z,.15)/scale;
    let e = 1./scale;
    var push = vec3(0.);
    var out = vec2(0.);
    // Each is a little askew, so that no mountain shows the part that its neighbour does.
    if w.x > .02 {
        let s = cliff_at(hill,vec2(p.y+.37*p.x,-1.2*high-.21*p.x),vec2(.37*e,-1.2*rise.x-.21*e),vec2(e,-1.2*rise.y));
        push += w.x*vec3(0.,s.xy);
        out += w.x*s.zw;
    }
    if w.y > .02 {
        let s = cliff_at(hill,vec2(p.x+.43*p.y+23.,-1.2*high+.17*p.y),vec2(e,-1.2*rise.x),vec2(.43*e,-1.2*rise.y+.17*e));
        push += w.y*vec3(s.x,0.,s.y);
        out += w.y*s.zw;
    }
    if w.z > .02 {
        let s = cliff_at(hill,vec2(.8*p.x-.6*p.y,-.6*p.x-.8*p.y),vec2(.8,-.6)*e,vec2(-.6,-.8)*e);
        push += w.z*vec3(.8*s.x+.6*s.y,-.6*s.x+.8*s.y,0.);
        out += w.z*s.zw;
    }
    let broken = normalize(n-.8*push);
    return vec4(dot(broken-n,board.sun),out.x,broken.z-n.z,out.y);
}

// One colour out of four, for plains, grassland, desert and tundra.
fn blended(b: vec4f, plains: vec3f, grass: vec3f, desert: vec3f, tundra: vec3f) -> vec3f {
    return b.x*plains+b.y*grass+b.z*desert+b.w*tundra;
}

// `lie` is the way the ground faces and its rock, `facing` how it stands to the sun, `stroke` the brush stroke here, `b` the
// grounds round it, `ranged` how much of the stone is of a high range, and `sea_cliff` how much is a coastal cliff face.
// All of these change slowly from hex to hex, so that a range has one stone that drifts along it.
fn crag(p: vec2f, lie: vec4f, facing: f32, stroke: f32, b: vec4f, ranged: f32, sea_cliff: f32, scale: f32) -> vec3f {
    let high = height_at(p);
    let steep = smoothstep(.5,1.3,length(lie.xy)/max(lie.z,.05));
    // The colour follows the form: pale on ribs and edges and toward the sun, dark and cool in the gullies. Noise only
    // roughens it, or the stone has patches like a dappled hide.
    let form = clamp(.42+.75*(facing-.62)+8.*standing(p),0.,1.);
    // Its own colour by climate: brown on dry plains and in green country, tawny in the desert, slate in the cold. They are near
    // enough to each other that a range which crosses from one to the next stays one range.
    // The board's light shades the faces that turn from the sun, so the dark paint is not much darker.
    var dark = blended(b,vec3(112.,103.,94.),vec3(110.,103.,94.),vec3(119.,103.,89.),vec3(103.,102.,101.));
    var own = blended(b,vec3(137.,122.,104.),vec3(135.,122.,104.),vec3(145.,124.,101.),vec3(127.,124.,117.));
    var pale = blended(b,vec3(170.,152.,129.),vec3(166.,152.,129.),vec3(178.,155.,127.),vec3(162.,158.,150.));
    // A high range or sea cliff is weathered cool grey-brown stone. In the desert it stays browner.
    let grey = max(ranged,.6*sea_cliff)*(1.-.75*b.z);
    dark = mix(dark,vec3(98.,92.,87.),grey);
    own = mix(own,vec3(118.,111.,104.),grey);
    pale = mix(pale,vec3(154.,146.,136.),grey);
    var s = mix(mix(dark,own,smoothstep(0.,.5,form)),pale,smoothstep(.5,1.,form));
    let scan_w = max(ranged,sea_cliff);
    var scan = vec4(0.,.5,0.,0.);
    if scan_w > 0. {
        let coast_rock = sea_cliff > ranged;
        let k = select(1.,.84,coast_rock);
        scan = mix(scan,scanned(coast_rock,k*p,k*high,lie.xyz,scale/k),scan_w);
    }
    // Dark cracks, and light on the edges that turn to the sun.
    let crack = 1.-smoothstep(.05,.42,scan.y);
    s *= (1.+.5*scan.w)*(1.+clamp(1.15*scan.x,-.48,.6))*mix(vec3(1.),vec3(.58,.58,.62),crack*scan_w);
    // A little grit, too fine to make patches.
    s *= 1.+.2*sided(p,high,lie.xyz,1.9,scale);
    // A few long beds run across the faces, some pale and some dark, none as thick as the next.
    let bed = high+.3*dot(p,vec2(.8,-.6))+4.*grain(p,.03,scale);
    let beds = grain(vec2(bed,7.3),.19,3.*scale);
    let ledge = grain(vec2(bed,19.1),.45,3.*scale);
    s *= 1.+(1.-.75*ranged)*steep*(1.+.4*b.z)*(.12*smoothstep(.08,.16,beds)-.11*smoothstep(.10,.18,-beds)+.24*ledge);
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
    // A high range has more of it, with old ice in the hollows.
    var line = .70+.24*b.z-.18*b.w;
    line = mix(line,min(line,.57+.27*b.z),ranged);
    // There it lies on the ledges and in the cracks, and the broken faces between them stay bare.
    // The summits are white. A face in the shade has no small spots of it, which would glitter there.
    let lit = smoothstep(.2,.5,facing);
    let rest = ranged*(1.-.85*smoothstep(line-.02,line+.07,lie.w))*smoothstep(.3,.9,length(lie.xy)/max(lie.z,.05))*(lit*(.55*scan.z+.22*(.5-scan.y))-.03-.05*(1.-lit)-.12*(1.-smoothstep(.30,.50,lie.w)));
    let snow = smoothstep(line-.03-.05*ranged*b.z,line+.04,lie.w+.03*stroke+.16*beds*steep*(1.-ranged)+rest-1.2*clamp(standing(p),-.05,.05));
    var w = mix(vec3(184.,187.,192.),vec3(234.,229.,218.),smoothstep(.25,.75,form));
    w = mix(w,vec3(160.,184.,200.),.2*ranged*smoothstep(.01,.03,-standing(p)));
    w *= 1.+clamp(.6*scan.x,-.3,.12);
    return mix(s,w,snow)/255.;
}

// Broad blocks on the sides of dry hills. Their light and shadow come from the
// scan, not the downhill brush strokes on the ground above them.
fn hill_face(ground: vec3f, p: vec2f, n: vec3f, steep: f32, desert: f32, scale: f32, hill: f32, facing: f32) -> vec3f {
    // A sharp bend over one sample on otherwise level ground is no cliff.
    let across = 2.8*normalize(n.xy);
    let rise = height_at(p-across)-height_at(p+across);
    if rise < 2.4 { return ground; }

    let high = height_at(p);
    let stone = scanned(true,.84*p,.84*high,n,scale/.84);
    let broken = stone.y-.5;
    let split = broken+.42*stone.w;
    let cover = smoothstep(2.4,4.2,rise)*smoothstep(.54,.78,steep+.72*split);
    let colour = mix(vec3(153.,130.,100.),vec3(174.,149.,112.),desert)/255.;
    // A broad lit lip and a shadow inside the joint below each block.
    let gap = 1.-smoothstep(.17,.36,stone.y);
    let lip = smoothstep(.55,.79,stone.y);
    var relief = .95*stone.x+.36*stone.w+.26*lip-.36*gap;
    if desert > .01 {
        // Sandstone lies in nearly level beds. Breaks in the scan interrupt them.
        let bed = fract((high+.034*p.x+1.6*split)/5.8);
        let rim = smoothstep(.46,.79,bed)*(1.-smoothstep(.81,1.,bed));
        let base = 1.-smoothstep(.0,.32,bed)+smoothstep(.88,1.,bed);
        relief += desert*(.25*rim-.25*base-.10*lip);
    }
    // Sand reflects light into the lee side. Keep the joints legible there.
    let bounce = .18*desert*(1.-smoothstep(-.25,.55,facing));
    let light = (.86+bounce+.25*clamp(facing,0.,1.))*(1.+clamp(relief,-.48,.5));
    // On sunny faces keep some of the ground's light. Otherwise a wide
    // block can be one flat colour, or a bright bank can look like a hollow.
    let cap = 1.5-.38*desert;
    let luma = vec3(.30,.59,.11);
    let base = dot(ground,luma)/dot(colour,luma);
    let bed = base*(.94+.55*clamp(relief,-.48,.0));
    let retain = .35*smoothstep(.15,.55,facing);
    let lit = colour*mix(min(cap,light),min(cap,bed),retain);
    // When the sun faces a Plains ledge head on, even a broad block has
    // almost no shadow. Keep the dry earth visible between its joints.
    let sunny = (1.-desert)*smoothstep(.60,.90,facing);
    let earth = ground*(1.+clamp(relief,-.48,.08));
    return mix(ground,mix(lit,earth,sunny),hill*cover);
}
