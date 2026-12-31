// What covers open land, after ground.wgsl: turf that runs from lush to dry over a region, bare soil, gravel and small flowers.
// It is painted with the ground (`land`) and costs a frame nothing. All of it follows the land and not the hexes, and asks
// only what `grounds_at`, the shore and the heights tell of land the seat knows.

// Turned a little between one fineness and the next, so that no two share the lines of their grids.
const TURN = mat2x2f(.8,.6,-.6,.8);

// Hummocks and hollows from 25 units wide down to a blade of grass: how high a place lies among them, from about -1 to 1, and
// how much more light it catches than level ground. The sun stands still over the board, so the light may be painted.
struct Lumps { high: f32, fine: f32, light: f32, fall: vec2f }
fn lumps_at(p: vec2f, scale: f32) -> Lumps {
    var out: Lumps;
    var q = p*.041+vec2(7.3,2.9);
    var each = .041;
    var sun_ = board.sun.xy;
    var east = vec2(1.,0.);
    var south = vec2(0.,1.);
    for (var i = 0; i < 6; i++) {
        let shows = smoothstep(.7,2.2,scale/each);
        // The rest are finer still.
        if shows <= 0. { break; }
        let s = raw_swell(q)*shows;
        out.light -= dot(s.zy,sun_)*LIT[i];
        if i < 3 {
            out.high += s.x*(1.-.22*f32(i));
            out.fall += vec2(dot(s.zy,east),dot(s.zy,south))*(1.-.25*f32(i));
        } else { out.fine += s.x*.8; }
        q = TURN*q*2.13+vec2(17.,-9.);
        sun_ = TURN*sun_;
        east = TURN*east;
        south = TURN*south;
        each *= 2.13;
    }
    return out;
}
const LIT = array<f32,6>(.05,.085,.12,.13,.12,.09);

// From bare and dry to lush, in the screen's own colours.
fn sward(t: f32) -> vec3f {
    let at = clamp(t,0.,1.)*4.;
    let k = min(i32(at),3);
    return mix(SWARD[k],SWARD[k+1],smoothstep(0.,1.,at-f32(k)))/255.;
}
const SWARD = array<vec3f,5>(vec3(177.,159.,114.),vec3(191.,175.,125.),vec3(170.,171.,115.),vec3(137.,155.,105.),vec3(107.,131.,90.));

// Small round things in one cell of so many units each, `share` of the cells having one: its cover, the light on it, and its luck.
fn dotted(p: vec2f, cell: f32, share: f32, size: f32, salt: u32, scale: f32) -> vec3f {
    let clear = smoothstep(1.2,2.6,cell*size*scale);
    if clear <= 0. || share <= 0. { return vec3(0.); }
    let soft = .06+.5/(scale*cell);
    let home = vec2i(floor(p/cell));
    var out = vec3f(0.);
    for (var k = 0; k < 4; k++) {
        let step_ = select(vec2(-1),vec2(1),fract(p/cell) > vec2(.5))*vec2(k&1,k>>1);
        let r = toss(home+step_,salt);
        if r.z > share { continue; }
        let off = (p/cell-(vec2f(home+step_)+.25+.5*r.xy))*vec2(1.,1.2);
        let own = size*(.5+.7*r.w);
        let cover = 1.-smoothstep(own-soft,own+soft,length(off));
        if cover > out.x { out = vec3(cover,dot(off,board.sun.xy)/own,r.w); }
    }
    return vec3(out.x*clear,out.yz);
}

// Open grassland and plains at `q`. `wet` is how near water is, `steep` the slope, `over` how far it stands over the land round it.
fn covered(q: vec2f, g: Grounds, wet: f32, steep: f32, l: Lumps, scale: f32) -> vec3f {
    let share = max(g.biome.x+g.biome.y,1e-4);
    let green = g.biome.y/share;
    // The slow drift of a region, over two to seven hexes, then patches within a hex. Neither has the hexes' own width.
    let region = 1.15*grain(q+vec2(311.,47.),.0051,scale)+.8*grain(q.yx+vec2(31.,177.),.0123,scale);
    let patch_ = .75*grain(TURN*q,.031,scale)+.5*grain(q+vec2(9.,83.),.079,scale)+.22*l.high;
    // Deserts dry the land beside them, woods and water keep it green. Grassland never turns to straw, nor plains to turf.
    let home = mix(.22,.78,green)-.3*g.biome.z+.12*g.wood+.30*wet-.10*g.hills;
    let t = clamp(home+.42*region+.38*patch_,mix(0.,.67,green),mix(.33+.07*wet,1.,green))+.10*l.fine;
    var c = sward(t);
    // Bare earth where it is dry, steep or trodden by weather: whole scalds in the plains, a few worn places in the grass.
    let raw = grain(q.yx+vec2(55.,13.),.024,scale)+.62*grain(TURN*q+vec2(5.,61.),.066,scale)+.30*grain(q,.19,scale)+.16*l.fine;
    let edge = mix(.13,.47,green)+.25*wet+.12*g.wood-.16*smoothstep(.25,.8,steep)*g.hills+.12*region;
    let soil = smoothstep(edge,edge+.09,raw);
    if soil > 0. {
        var earth = mix(vec3(164.,142.,104.),vec3(138.,120.,90.),clamp(.55*green+.5*wet+.5*patch_,0.,1.))/255.;
        // In the grass it is damp and dull, or a player would take it for Plains.
        earth = mix(earth,vec3(130.,131.,93.)/255.,.7*green)*(1.+.16*l.fine);
        let stone = dotted(q,2.6,.34,.20,61u,scale);
        earth = mix(earth,mix(vec3(138.,128.,110.),vec3(196.,186.,164.),stone.z)/255.*(1.+.25*stone.y),stone.x);
        c = mix(c,earth,mix(.66,.55,green)*soil);
    }
    // Turf stands a little over the earth and darkens it along its edge.
    c *= 1.-.17*smoothstep(edge-.07,edge,raw)*(1.-soil);
    // Coarse tussocks, darker below and dry at their tips.
    var clump = vec3f(0.);
    if soil < 1. { clump = dotted(TURN*q,5.2,mix(.42,.55,green),.33,71u,scale); }
    c = mix(c,c*mix(vec3(.82,.88,.74),vec3(1.12,1.07,.90),clump.z)*(1.+.16*clump.y),.62*clump.x*(1.-soil));
    // Flowers, in meadows here and there.
    var meadow = smoothstep(.4,.6,t)*(1.-soil)*(1.-g.wood);
    if meadow > 0. { meadow *= smoothstep(.10,.24,grain(q+vec2(133.,71.),.037,scale)); }
    if meadow > 0. {
        let bloom = dotted(q+3.7,1.5,.30*meadow,.17,83u,scale);
        c = mix(c,select(vec3(236.,226.,196.),vec3(226.,196.,104.),grain(q,.05,scale) > 0.)/255.,.8*bloom.x);
    }
    // Under trees lies dark litter.
    c = mix(c,vec3(108.,100.,66.)/255.*(1.+.25*l.fine),.55*g.wood*smoothstep(-.25,.25,raw+.2));
    return c;
}

// The sides of a hill at `q`: gullies that run down them (`down` is the way), and stone where the turf has slid off, so that no
// two hills are the same smooth dome.
fn weathered(hill: vec3f, q: vec2f, down: vec2f, steep: f32, b: vec4f, l: Lumps, scale: f32) -> vec3f {
    let slope = smoothstep(.10,.42,steep);
    // Along the hill they are narrow, and down it they are long.
    let across = vec2(-down.y,down.x);
    let bent = q+3.*vec2(grain(q,.07,scale),grain(q.yx,.071,scale));
    let gully = smoothstep(.02,.34,grain(vec2(dot(bent,across)*.21,dot(bent,down)*.05)+vec2(19.,3.),1.,scale*.2)+.12*l.fine);
    var h = hill*(1.-.20*gully*slope);
    // Rain has worn the turf off the slopes in ragged runs, down to the earth of its own land: more of it in dry country.
    let worn = smoothstep(.04,.20,grain(vec2(dot(bent,across)*.10,dot(bent,down)*.045)+vec2(61.,7.),1.,scale*.1)+.45*grain(q,.11,scale)
        +.07+.13*b.x+.14*l.fine)*smoothstep(.05,.17,steep)*(b.x+b.y);
    let bared = mix(vec3(124.,115.,78.),vec3(143.,114.,80.),b.x/max(b.x+b.y,.01))/255.;
    h = mix(h,bared*(1.-.25*gully*slope+.22*l.fine),mix(.58,.78,b.x)*worn);
    // Low stones lie loose in it.
    let loose = dotted(q,4.2,.50*worn,.26,97u,scale);
    h = mix(h,mix(vec3(134.,125.,106.),vec3(188.,178.,156.),loose.z)/255.*(1.+.28*loose.y),.85*loose.x);
    let slid = .10*b.x+grain(q+vec2(29.,101.),.043,scale)+.55*grain(TURN*q,.13,scale)+.18*l.fine;
    // Only streaks of it, high on the steepest side.
    let scar = smoothstep(.21,.28,slid)*smoothstep(.20,.38,steep)*(1.-.65*b.z);
    if scar > 0. {
        // Beds of stone lie level across it, one paler than the next.
        let bed = grain(vec2(height_at(q)*1.1+.5*l.high,q.x*.04+q.y*.03),1.,scale*.9);
        let block = stones(q*1.15,scale/1.15);
        var stone = mix(vec3(146.,136.,116.),vec3(178.,167.,143.),clamp(.5+1.6*bed,0.,1.))/255.;
        stone = mix(stone,vec3(150.,154.,152.)/255.,b.w);
        // Sandstone, as warm as the sand round it.
        stone = mix(stone,vec3(196.,164.,122.)/255.,b.z);
        stone *= 1.+block.x*(.22*block.y+.22*(block.z-.5))+.14*l.fine;
        h = mix(h,stone,.55*scar);
        // The turf over it throws a thin shadow.
    }
    return h*(1.-.20*smoothstep(.14,.21,slid)*(1.-smoothstep(.21,.26,slid))*smoothstep(.20,.38,steep));
}

// Desert at `q`, over the sand of its own painting: pale drifts and red ground over a region, and between the dunes a pavement of
// gravel and cracked clay. `dune` is how much of a dune lies here. On `hills` there is none: dark ground hides which side is lit.
fn parched(sand: vec3f, q: vec2f, dune: f32, hills: f32, l: Lumps, scale: f32) -> vec3f {
    let region = 1.1*grain(q+vec2(411.,17.),.0062,scale)+.6*grain(q.yx+vec2(71.,7.),.019,scale);
    var c = sand*mix(vec3(1.02,1.02,1.02),vec3(1.01,.95,.87),smoothstep(-.30,.45,region+.15*l.high));
    let bare = grain(TURN*q+vec2(3.,57.),.021,scale)+.55*grain(q,.061,scale)+.28*grain(q.yx,.17,scale)+.12*l.fine;
    let pave = smoothstep(.06,.17,bare)*(1.-.8*dune)*(1.-smoothstep(.3,.8,hills));
    if pave > 0. {
        var hard = mix(vec3(196.,168.,130.),vec3(180.,160.,134.),smoothstep(-.2,.3,grain(q,.033,scale)))/255.*(1.+.2*l.fine);
        let stone = dotted(q,2.9,.55,.24,64u,scale);
        hard = mix(hard,mix(vec3(146.,124.,100.),vec3(214.,194.,162.),stone.z)/255.*(1.+.28*stone.y),stone.x);
        c = mix(c,hard,.66*pave);
    }
    // Wind has cut a low step round the edge of it.
    return c*(1.-.12*smoothstep(.0,.06,bare)*(1.-smoothstep(.06,.12,bare))*(1.-dune)*(1.-smoothstep(.3,.8,hills)));
}
