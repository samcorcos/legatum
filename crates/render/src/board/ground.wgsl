// The board's ground, after light.wgsl and ground_shared.wgsl. Its paint is worked out once into stored pages
// (`paint_page`) and only read and lit in a frame (`ground_color`). The paintings are the painted map's own, laid
// where that map has them. The host sends the shores and rivers.
@group(1) @binding(0) var heights: texture_2d<f32>;
@group(1) @binding(1) var lay: texture_2d<f32>;
@group(1) @binding(5) var grounds: texture_2d_array<f32>;
@group(1) @binding(7) var wonders: texture_2d_array<f32>;
// The ground round each kind of land work, facing north, and under each town: how far off the work or the nearest house
// stands, and how dark the earth is.
@group(1) @binding(8) var yards: texture_2d_array<f32>;
// The scanned rock of the high ranges (`scanned` in crag.wgsl), a single texel until it is here, and till then no range is high. Only the pages are painted with
// it, in place of the stored ground: a shader may read 16 pictures, and the one that draws the ground reads that many.
@group(2) @binding(0) var cliff: texture_2d<f32>;
// The smaller scan built into the renderer is always available for hills.
@group(2) @binding(1) var hill_stone: texture_2d<f32>;
// Which blocks of the marks have a line in them or half a block away.
@group(2) @binding(3) var lines: texture_2d<f32>;

const MARGIN = 48.;
const WOOD = 1u;
const HILLS = 2u;
const PEAKS = 3u;
const BURNT = 4u;
const TOWN = 64u;
const WALLED = 128u;
// How much ground a town's map covers (`works::TOWN`).
const ROUND = 130.;
// The layers of `yards` that are land works' (`works::YARDS`). Then one for each town.
const YARDS = 29u;
// Those of a pasture and of a ranch, among them.
const PASTURE = 3u;
const RANCH = 4u;
// What a hex's own ground is.
const DESERT = 2u;
const TUNDRA = 3u;
// Natural wonders, in the order of their pack. Then every one an empire built (`GROUND` in landmarks.rs).
const BUILT = 15u;
const ULURU = 1u;
const CANYON = 2u;
const FUJI = 4u;
const CAUSEWAY = 5u;
const BAY = 7u;
const REEF = 8u;

// ---- where things are
fn wonder_of(hex: vec4u) -> u32 { return (hex.z>>4u)&31u; }
fn height_at(p: vec2f) -> f32 {
    return textureSampleLevel(heights,clamped,(p+MARGIN)/vec2f(textureDimensions(heights)),0.).x;
}
// Hexes of different fineness meet without a gap: on its outline each takes the height straight between the same points,
// 6 units apart.
fn rim_height(at: vec2f, hex: vec2f) -> f32 {
    for (var i = 0; i < 6; i++) {
        let a = f32(i)*1.0471976;
        let d = vec2(cos(a),sin(a));
        if dot(at,d) < 31.1719 { continue; }
        let t = vec2(-d.y,d.x);
        let s = dot(at,t)/6.+3.;
        let k = clamp(floor(s+.001),0.,5.);
        let foot = hex+d*31.176915;
        return mix(height_at(foot+t*(k-3.)*6.),height_at(foot+t*(k-2.)*6.),clamp(s-k,0.,1.));
    }
    return height_at(at+hex);
}

// ---- noise
fn swell_at(q: vec2f, pixels: f32) -> vec3f {
    return raw_swell(q)*smoothstep(vec2(.86,1.74),vec2(2.41,4.28),vec2(pixels)).xyy;
}
// ---- the paint
// A painting, `units` of the map across, read as fine as this page is.
fn painting(p: vec2f, units: f32, layer: i32, scale: f32) -> vec4f {
    let e = 1./(units*scale);
    return textureSampleGrad(grounds,repeated,p/units,layer,vec2(e,0.),vec2(0.,e));
}
// The surface that shows a color of the painted map, whose paintings are pictures of land already in the light.
fn unlit(paint: vec3f) -> vec3f {
    let b = .92-.36*paint;
    return (sqrt(b*b+.72*paint)-b)/(.36*vec3(1.122,1.078,1.039));
}
fn brushed(r: f32, g: f32, b: f32) -> vec3f { return sqrt(unlit(pow(vec3(r,g,b)/255.,vec3(2.2)))); }
// How far a place lies from the water of a river, less than 0 in it. The board's rivers are a little wider than the
// painted map's (`Shores::at` in land.rs).
fn from_river(here: Shore, half_: f32) -> f32 {
    return here.half_width-half_-here.inside;
}
fn half_river(here: Shore) -> f32 {
    return max(1.2*here.half_width,mix(.75,2.16,smoothstep(.45,1.25,here.half_width)));
}
// How much of a river is ordinary, desert and mountain. Mountains or tundra on either bank win, then desert, and each runs
// into the next within half a hex side.
fn kinds_at(p: vec2f) -> vec3f {
    let row = i32(floor(p.y/DOWN));
    var share = vec3(1e-9,0.,0.);
    for (var r = row; r <= row+1; r++) {
        let col = i32(floor(p.x/ACROSS-.5*f32(r&1)));
        for (var c = col; c <= col+1; c++) {
            let hex = hex_at(vec2(c,r));
            let ground = hex.y&255u;
            if ground > 3u { continue; }
            let d = distance(p,middle(vec2(c,r)));
            share += exp(-.0018*d*d)*vec3(1.,f32(ground == 2u),f32(ground == 3u || (hex.z&3u) == PEAKS));
        }
    }
    let cold = smoothstep(.08,.2,share.z/share.x);
    let dry = smoothstep(.08,.2,share.y/share.x)*(1.-cold);
    return vec3(1.-cold-dry,dry,cold);
}
// A river: a green strip, pale banks, a dark line, then water that is deeper in the
// middle, all of it brushed along the flow. A road keeps its paint up to the water. Then the water's own colour, how far
// off it lies, and how much of the ground it covers.
struct River { color: vec3f, water: vec3f, far: f32, wet: f32 }
fn rivered(ground: vec3f, p: vec2f, here: Shore, road: f32, keep: f32, scale: f32) -> River {
    let pixel = 1./scale;
    let half_ = max(half_river(here),.9*pixel);
    // Its edge is uneven, but a thin one never breaks up.
    let far = from_river(here,half_)+(.5*grain(p,.31,scale)+.2*grain(p,.93,scale))*min(1.,.6*half_);
    let east = shore_at(p+vec2(1.,0.)).inside-shore_at(p-vec2(1.,0.)).inside;
    let south = shore_at(p+vec2(0.,1.)).inside-shore_at(p-vec2(0.,1.)).inside;
    let way = half_turn(double(vec2(-south,east)+vec2(1e-4,0.)));
    let kind = kinds_at(p);
    let over = brushed_on(p,way,vec2(4.3,.62),.12,31u,scale);
    let under = brushed_on(p,way,vec2(4.,.45),.12,37u,scale);
    var c = pow(ground,vec3(1./2.2));
    // A bar of sand and pebbles lies along one bank and gives way to grass that stands right over the water. Which bank it
    // is changes on the way down. Toward the sea both are sand.
    let shore = 1.-smoothstep(5.,17.,here.inland);
    let bar = max(shore,smoothstep(-.14,.2,grain(p,.043,scale)+.22*dot(normalize(vec2(east,south)+vec2(1e-4,0.)),vec2(.5,.866))*sign(grain(p,.017,scale))));
    let bank = (1.-smoothstep(mix(.1,2.2,bar),mix(.7,3.6,bar),far+.5*over.shade*over.cover))*(1.-road)*keep;
    // It comes out of the grass with no sand round it.
    let sandy = smoothstep(.55,1.,here.half_width);
    let strip = (1.-smoothstep(.72,1.6*half_+3.6,far))*(1.-road)*keep;
    c = mix(c,c*vec3(214.,228.,190.)/255.,.55*strip*kind.x);
    let growth = mat3x3f(vec3(166.,184.,130.),vec3(150.,160.,102.),vec3(168.,176.,166.))*kind/255.;
    c = mix(c,growth,strip*dot(kind,vec3(.18,.7,.3))*smoothstep(-.35,.25,grain(p,.28,scale)+strip-.5));
    let sand = mat3x3f(vec3(206.,194.,158.),vec3(186.,160.,114.),vec3(160.,162.,156.))*kind/255.;
    c = mix(c,sand*(1.+.16*over.shade*over.cover-.14*under.cover*step(.2,under.shade)),.94*bank*sandy);
    let pebble = stones(p*.95,scale/.95);
    c = mix(c,mix(vec3(120.,116.,106.),vec3(188.,182.,168.),pebble.z)/255.*(1.+.35*pebble.y),pebble.x*bank*sandy*bar);
    let aa = .1+.5*pixel;
    c = mix(c,vec3(62.,64.,48.)/255.,mix(.72,.3,bar)*(1.-.8*shore)*(1.-smoothstep(.07-aa,mix(.75,.4,bar)+aa,far))*keep);
    let edge = mat3x3f(vec3(126.,162.,158.),vec3(122.,156.,142.),vec3(146.,180.,190.))*kind/255.;
    let deep = mat3x3f(vec3(86.,124.,126.),vec3(88.,121.,112.),vec3(98.,135.,147.))*kind/255.;
    var water = mix(edge,deep,mix(.95,.8,bar)*smoothstep(.05*half_,mix(.5,1.05,bar)*half_,-far));
    // It pales toward the sea.
    water = mix(vec3(150.,187.,172.)/255.,water,smoothstep(-1.,12.,here.inland+3.*grain(p,.12,scale)));
    water *= 1.+.10*over.cover*over.shade;
    water *= 1.+.16*under.cover*smoothstep(.45,.8,under.shade)-.13*under.cover*smoothstep(.45,.8,-under.shade);
    let wet = 1.-smoothstep(-aa,aa,far);
    c = mix(c,water,wet);
    return River(pow(c,vec3(2.2)),water,far,wet);
}

// Where a town has its square (`square` in plan.rs), or how far a road strays in its hex (`strays` in scatter.rs).
fn square_of(hex: vec4u) -> vec2f { return vec2(f32((hex.y>>8u)&15u),f32(hex.y>>12u))-8.; }
// How far a place lies from the middle of its hex's own road (`from_road` in scatter.rs): one bend through two of the
// edges' middles, or a star, either of them drawn aside in the middle of the hex. In a town they all meet on its square.
fn from_road(place: vec2f, bits: u32, square: vec2f) -> f32 {
    let at = place-select(square*(1.-smoothstep(6.,30.,length(place))),vec2(0.),(bits&TOWN) != 0u);
    var gates: array<vec2f,6>;
    var count = 0;
    for (var e = 0; e < 6; e++) {
        if ((bits>>u32(e))&1u) == 0u { continue; }
        let a = f32(e)*1.0471976;
        gates[count] = 31.8*vec2(cos(a),sin(a));
        count++;
    }
    var far = 1e3;
    if count == 2 && (bits&TOWN) == 0u {
        var last = gates[0];
        for (var k = 1; k <= 8; k++) {
            let t = f32(k)/8.;
            let next = (1.-t)*(1.-t)*gates[0]+t*t*gates[1];
            far = min(far,from_line(at,last,next));
            last = next;
        }
        return far;
    }
    // A town's road runs straight in through its gate and only then turns to the square (`ELBOW` in plan.rs).
    let town = (bits&TOWN) != 0u;
    for (var k = 0; k < count; k++) {
        let elbow = select(vec2(0.),gates[k]*(14./31.8),town);
        far = min(far,from_line(at,elbow,gates[k]));
        if town { far = min(far,from_line(at,elbow,square)); }
    }
    return far;
}
fn from_line(p: vec2f, a: vec2f, b: vec2f) -> f32 {
    let d = b-a;
    return distance(p,a+d*clamp(dot(p-a,d)/max(dot(d,d),1e-6),0.,1.));
}
// The same on a natural wonder. Round Uluru it keeps to the foot of the rock, and round the waterfalls and the bays to the hex's edge.
// North of the Grand Canyon roads meet where a piece stands, south of it they share one bridge (`crossing` in wonders.rs),
// and one that ends does so at the rim.
fn from_wonder_road(at: vec2f, bits: u32, wonder: u32) -> f32 {
    var far = 1e3;
    if wonder == CANYON {
        let north = vec2(-10.2,-6.2);
        let south = vec2(-25.1,4.4);
        let rim = vec2(-14.,22.);
        let top = vec2(2.9,-14.4);
        let cape = vec2(25.,-9.);
        if (bits&49u) != 0u && (bits&14u) != 0u { far = from_line(at,north,top); }
        if (bits&1u) != 0u { far = min(far,min(from_line(at,top,cape),from_line(at,cape,gate_at(0)))); }
        if (bits&2u) != 0u { far = min(far,from_line(at,rim,gate_at(1))); }
        if (bits&4u) != 0u { far = min(far,from_line(at,rim,gate_at(2))); }
        if (bits&6u) != 0u { far = min(far,from_line(at,south,rim)); }
        if (bits&8u) != 0u { far = min(far,from_line(at,south,gate_at(3))); }
        if (bits&16u) != 0u { far = min(far,from_line(at,top,gate_at(4))); }
        if (bits&32u) != 0u { far = min(far,from_line(at,top,gate_at(5))); }
        return far;
    }
    if wonder != ULURU {
        // By the back, from the first side with a road to the last (`along` in wonders.rs).
        var first = 6;
        var last = 0;
        for (var k = 0; k < 6; k++) {
            let e = (k+2)%6;
            if ((bits>>u32(e))&1u) == 0u { continue; }
            first = min(first,k);
            last = k;
            far = min(far,from_line(at,ring_at(f32(e)*1.0471976),gate_at(e)));
        }
        var round = fract(atan2(at.y,at.x)/6.2831853+4./6.)*6.;
        if round > 5.5 { round -= 6.; }
        return min(far,distance(at,ring_at((clamp(round,f32(first),f32(last))+2.)*1.0471976)));
    }
    let ring = vec2(28.8,26.3);
    // The widest gap between two roads stays open.
    var widest = 0;
    var opens = 0;
    for (var e = 0; e < 6; e++) {
        if ((bits>>u32(e))&1u) == 0u { continue; }
        let gate = gate_at(e);
        far = min(far,from_line(at,normalize(gate)*ring,gate));
        var gap = 1;
        while ((bits>>u32((e+gap)%6))&1u) == 0u { gap++; }
        if gap > widest { widest = gap; opens = e; }
    }
    let round = fract(atan2(at.y/ring.y,at.x/ring.x)/6.2831853+1.)*6.;
    let past = round-f32(opens)+select(0.,6.,round < f32(opens));
    if past >= f32(widest) { far = min(far,abs(length(at/ring)-1.)*27.); }
    return far;
}
// Where the road round the back of a wonder runs, at a bearing clockwise from the east (`ring` in wonders.rs).
fn ring_at(bearing: f32) -> vec2f {
    let c = cos(bearing);
    let s = -sin(bearing);
    let sides = pow(abs(vec3(c,.5*c+.8660254*s,.5*c-.8660254*s)),vec3(6.));
    let own = 1.+(sin(1.-5.*bearing)+sin(2.-3.*bearing))/2.;
    return vec2(c,-s)*28.044*pow(sides.x+sides.y+sides.z,-1./6.)*(1.-.015*own);
}
fn gate_at(e: i32) -> vec2f { return ACROSS/2.*vec2(cos(f32(e)*1.0471976),sin(f32(e)*1.0471976)); }
// Small stones lying about: how much of one is here, the light on it, and which stone it is.
fn stones(p: vec2f, scale: f32) -> vec3f {
    if scale <= 3. { return vec3(0.); }
    let soft = .04+.5/scale;
    var out = vec3(0.);
    for (var k = 0; k < 9; k++) {
        let cell = vec2i(floor(p/1.5))+vec2(k%3-1,k/3-1);
        // The largest is .47 wide.
        let gap = max(vec2f(cell)*1.5-p,p-vec2f(cell+1)*1.5);
        if max(gap.x,1.25*gap.y) > .48+soft { continue; }
        let r = toss(cell,61u);
        if r.z > .42 { continue; }
        let off = (p-(vec2f(cell)+r.xy)*1.5)*vec2(1.,1.25);
        let size = .13+.34*r.w*r.w;
        let cover = 1.-smoothstep(size-soft,size+soft,length(off));
        if cover > out.x { out = vec3(cover,dot(off,board.sun.xy)/size,r.w); }
    }
    return vec3(out.x*smoothstep(3.,7.,scale),out.yz);
}
// Paving in uneven rows: how much of a stone covers this place, and its shade.
fn slabs(p: vec2f, scale: f32) -> vec2f {
    let q = (p+.5*vec2(grain(p,.3,99.),grain(p+31.,.3,99.)))/vec2(.5,.36);
    let row = floor(q.y);
    let x = q.x+7.*toss(vec2(i32(row),0),83u).x;
    var stone = vec2i(i32(floor(x)),i32(row));
    // Every joint lies a little to one side of its place.
    var start = f32(stone.x)+.3*toss(stone,84u).x;
    if x < start { stone.x -= 1; start = f32(stone.x)+.3*toss(stone,84u).x; }
    let to = f32(stone.x)+1.+.3*toss(stone+vec2(1,0),84u).x;
    let side = min(x-start,to-x)*.5;
    let end = min(fract(q.y),1.-fract(q.y))*.36;
    // Its corners are worn round.
    let in_ = max(0.,.08-length(max(vec2f(.08)-vec2(side,end),vec2f(0.))));
    return vec2(smoothstep(0.,.07+.3/scale,in_),toss(stone,85u).z);
}
// A road's course at a place: how far off its middle runs, how near ways meet, half its width, and how much of it is left
// where it leads no further. `rough` makes that end uneven.
struct Course { way: f32, meets: f32, half_: f32, on: f32 }
// How far a place lies from the line of a town's Walls, both counted from the town's middle. 0 yard: far.
fn from_walls(at: vec2f, hex: vec4u) -> f32 {
    let yard = hex.w>>8u;
    if (hex.w&WALLED) == 0u || yard == 0u || any(abs(at) > vec2(.5*ROUND)) { return 1e3; }
    return 10.2*textureSampleLevel(yards,clamped,at/ROUND+.5,YARDS+yard-1u,0.).z;
}
// A road that leads to a pasture ends at the gate in its fence (`Feet::fence`).
fn fenced(hex: vec4u) -> bool {
    let layer = hex.w>>11u;
    return (hex.w&TOWN) == 0u && (hex.w>>8u) != 0u && (layer == PASTURE || layer == RANCH);
}
// `gates` is how far off the nearest Walls run. They may be those of a town in the next hex.
fn course(at: vec2f, hex: vec4u, wonder: u32, rough: f32, pixel: f32, gates: f32) -> Course {
    let bits = hex.w;
    let ways = countOneBits(bits&63u);
    let open = (bits&TOWN) == 0u && wonder == 0u;
    // In a town it frays out on the square, over less ground.
    let ends = select(smoothstep(1.,16.,length(at)+rough),smoothstep(0.,9.,distance(at,square_of(hex))+.7*rough),(bits&TOWN) != 0u);
    let on = select(1.,select(ends,smoothstep(24.,30.,length(at)+.4*rough),fenced(hex)),ways == 1u && wonder == 0u);
    let wide = select(2.55,1.9,(bits&TOWN) != 0u);
    let gate = mix(1.27,wide,smoothstep(2.75,6.05,gates));
    let half_ = max(gate*mix(.45,1.,on),1.3*pixel);
    var way = 0.;
    if wonder == 0u { way = from_road(at,bits,square_of(hex)); } else { way = from_wonder_road(at,bits,wonder); }
    let meets = select(0.,1.-smoothstep(2.,10.,distance(at,square_of(hex))),ways > 2u && open);
    return Course(way,meets,half_,on);
}
// The road over the ground: a bed of packed earth with a little of the ground's own colour in it, dusty on dark ground and
// brown on pale dry ground or snow, so that it can be told from all of them and still lies in the land. Its edge is soft and
// uneven, with a dark bank, and neither is ever too narrow to see. Near by, wheels have worn two tracks in it with a little
// grass between them. Where ways meet it is no wider than they are, and the tracks give out. It draws in to fit the gate of
// a walled town, and where it leads no further the grass takes it back. The last value is how much of the ground is road.
fn roaded(ground: vec3f, p: vec2f, at: vec2f, hex: vec4u, wonder: u32, scale: f32, gates: f32, past: f32) -> vec4f {
    let bits = hex.w;
    if (bits&63u) == 0u { return vec4(ground,0.); }
    let pixel = 1./scale;
    let open = (bits&TOWN) == 0u && wonder == 0u;
    let own = course(at,hex,wonder,4.*grain(p,.35,scale),pixel,gates);
    let way = own.way;
    let meets = own.meets;
    let half_ = own.half_;
    let on = own.on;
    let bank = max(select(.8,1.5,open),1.1*pixel);
    let grass = brushed_on(p,vec2(.33,.944),vec2(2.7,.5),.9,41u,scale);
    let blades = grass.shade*grass.cover;
    let far = way+.9*grain(p,.19,scale)+.7*grain(p,.7,scale)+.6*grain(p,2.1,scale)+.9*blades;
    let ragged = far+.9*grain(p,.4,scale)+.9*grain(p,1.3,scale);
    let soft = .4+.4*pixel;
    let road = (1.-smoothstep(half_-soft,half_+soft,far))*smoothstep(0.,.45,on+.5*blades*(1.-on));
    let edge = (1.-smoothstep(half_+.45*bank,half_+1.25*bank+.4*pixel,ragged))*on;
    let dusty = (1.-smoothstep(half_+bank,half_+bank+3.2,ragged))*on;
    // The tracks keep to their line, whatever the banks do.
    let near_ = smoothstep(1.6,3.2,scale)*(1.-meets);
    let rut = near_*(1.-smoothstep(.12*half_,.3*half_+.35*pixel,abs(way+.35*grain(p,.3,scale)+.2*grain(p,1.1,scale)-.5*half_)));
    let crown = near_*(1.-smoothstep(.12*half_,.3*half_,way))*smoothstep(-.05,.25,grain(p,.17,scale)+.4*blades);
    let light = pow(dot(ground,vec3(.2126,.7152,.0722)),.4545);
    // Snow is as pale as sand, but has none of its warmth. A road over it is a darker brown.
    let cold = 1.-smoothstep(.1,.4,1.-ground.z/max(ground.x,.001));
    let pale = mix(smoothstep(.68,.82,light+.10*grain(p,.12,scale)),smoothstep(.60,.76,light+.10*grain(p,.12,scale)),cold);
    // The wash over remembered land takes much of a road's contrast, so there it keeps more of its own. `past` is how far a
    // place has gone from in sight to remembered, so that a road changes with the land round it and not at a hex's side.
    var bed = mix(vec3(204.,184.,145.),vec3(160.,132.,94.),pale);
    var worn_ = mix(vec3(233.,217.,183.),mix(vec3(198.,171.,130.),vec3(180.,152.,112.),cold),pale);
    bed = mix(bed,mix(vec3(214.,198.,162.),vec3(146.,116.,80.),pale),mix(.8,.6,cold)*past);
    worn_ = mix(worn_,mix(vec3(236.,224.,196.),mix(vec3(198.,171.,130.),vec3(166.,136.,98.),cold),pale),mix(.8,.6,cold)*past);
    var c = mix(bed,worn_,1.-smoothstep(.3*half_,half_,far+.8*grain(p,.6,scale)))/255.;
    c *= 1.+.12*grain(p,.46,scale)+.14*grain(p,1.6,scale)+.05*blades;
    c = mix(c,vec3(150.,124.,88.)/255.,.62*rut);
    let stone = stones(p,scale);
    c = mix(c,mix(vec3(140.,135.,124.),vec3(196.,190.,176.),stone.z)/255.*(1.+.22*stone.y),.7*stone.x*(1.-rut));
    var beside = mix(ground,ground*vec3(.85,.72,.52),.7*dusty);
    beside = mix(beside,pow(vec3(92.,72.,46.)/255.*(1.+.3*grain(p,1.1,scale)),vec3(2.2)),mix(.75,.95,smoothstep(.48,.64,light))*edge);
    let own_ = mix(pow(c,vec3(2.2)),ground,mix(mix(.08,.18,cold),mix(.03,.05,cold),past));
    return vec4(mix(beside,mix(own_,ground,.4*crown),road),road);
}
// The grass of a pasture, over what lies there: cropped short, so it is paler and more even than the grass outside. In a desert it is
// dry and sandy, and on snow it is last year's, with snow left on it. `off` is how far outside its edge a place lies.
fn grazed(ground: vec3f, p: vec2f, off: f32, biome: u32, scale: f32) -> vec3f {
    let own = sqrt(ground);
    let green = smoothstep(0.,.06,ground.g-ground.r);
    var sward = mix(own*vec3(1.06,1.04,.98),vec3(178.,186.,110.)/255.,.72*green);
    if biome == DESERT { sward = mix(own,vec3(188.,164.,106.)/255.,.62); }
    if biome == TUNDRA { sward = mix(own,vec3(164.,158.,116.)/255.,.8); }
    sward *= 1.+.14*grain(p,.14,scale)+.1*grain(p,.5,scale)+.1*grain(p,1.6,scale);
    // Here and there the herd has left a tuft, or worn the grass thin.
    let tuft = smoothstep(.1,.24,grain(p,.36,scale)+.35*grain(p,1.1,scale));
    let thin = smoothstep(.12,.3,grain(p+40.,.1,scale)+.3*grain(p,.4,scale));
    sward = mix(sward,sward*vec3(.74,.84,.68),.7*tuft);
    sward = mix(sward,sward*vec3(1.06,.94,.84),.8*thin);
    // The land outside comes in over its edge, in places far.
    var cover = .9*(1.-smoothstep(-3.5,1.5,off+8.*grain(p,.1,scale)+4.*grain(p,.27,scale)+2.*grain(p,.8,scale)));
    if biome == TUNDRA { cover *= 1.-.85*lying(p,0.,scale); }
    return mix(ground,sward*sward,cover);
}
// Where the land's own ground lies over a work's floor, as snow does in patches. There is more of it the higher `more` is.
fn lying(p: vec2f, more: f32, scale: f32) -> f32 {
    return smoothstep(.02,.13,grain(p+9.,.085,scale)+.5*grain(p+61.,.24,scale)+.3*grain(p,.7,scale)+more);
}
// The bare ground of a quarry, or of a mine where `spoil`. `off` is how far outside its outline a place lies, `near_` how far from what
// stands on it, `inside` how far from the sides of its hex, and `track` how much of a cart's way out of it is here. Its edge is ragged
// and lies elsewhere on every tile. It is of the land's own stone: sandstone and brown earth in a desert. The last value is how much it
// covers.
fn dug(ground: vec3f, p: vec2f, off: f32, near_: f32, inside: f32, track: f32, spoil: bool, biome: u32, scale: f32) -> vec4f {
    let coarse = 12.*grain(p,.052,scale)+7.*grain(p+23.,.13,scale);
    let fine_ = 2.6*grain(p,.42,scale)+1.3*grain(p,1.3,scale);
    let edge = max(min(off+1.5+coarse,near_-1.)+fine_,2.-inside+2.*grain(p,.3,scale));
    let speck = grain(p,1.6,scale);
    var bed: vec3f;
    if spoil {
        // Broken rock and dirt, tipped in streaks.
        let streak = grain(vec2(.9*p.x-.43*p.y,.35*(.43*p.x+.9*p.y)),.55,scale);
        bed = mix(vec3(124.,111.,97.),vec3(96.,85.,76.),smoothstep(-.15,.2,streak))/255.*(1.+.2*speck+.2*grain(p,.3,scale));
    } else {
        // Broken bedrock: the nearest two of the middles of some large slabs, no two of a size, and the crack between them.
        let q = p/11.+.5*vec2(grain(p,.13,scale),grain(p+57.,.13,scale));
        var first = vec2(9.); var second = 9.;
        for (var k = 0; k < 9; k++) {
            let cell = vec2i(floor(q))+vec2(k%3-1,k/3-1);
            let r = toss(cell,91u);
            let far = length(q-vec2f(cell)-.5-.95*(r.xy-.5))-.25*r.w;
            if far < first.x { second = first.x; first = vec2(far,r.z); } else { second = min(second,far); }
        }
        // It closes up in places.
        let crack = (second-first.x)*5.5+.6*grain(p,.9,scale)+2.6*max(grain(p+33.,.09,scale)+.12,0.);
        let dust = smoothstep(-.06,.2,grain(p+19.,.11,scale)+.35*grain(p,.45,scale));
        let damp = smoothstep(.1,.24,grain(p+71.,.1,scale)+.25*grain(p,.5,scale));
        bed = vec3(158.,149.,132.)/255.*(.85+.3*first.y)*(1.+.14*speck+.2*grain(p,.3,scale));
        bed = mix(bed,vec3(174.,164.,143.)/255.*(1.+.12*speck),.7*dust);
        bed *= 1.-.3*damp;
        bed *= 1.-(.5-.35*dust)*(1.-smoothstep(.1,.45+.5/scale,crack));
    }
    let lumps = stones(p,scale);
    bed = mix(bed,mix(vec3(96.,90.,84.),vec3(176.,168.,154.),lumps.z)/255.*(1.+.25*lumps.y),.8*lumps.x);
    // Round it the ground is trampled, and rubble lies on that, the less the further out.
    let earth = mix(vec3(158.,140.,112.),vec3(124.,110.,92.),f32(spoil))/255.*(1.+.2*speck+.16*grain(p,.46,scale));
    let trampled = max(.62*(1.-smoothstep(-.5,5.5,edge+4.*grain(p,.3,scale))),.75*track)*smoothstep(0.,2.5,inside);
    let pile = grain(p+5.,.8,scale)+.35*grain(p,2.1,scale);
    let heap = smoothstep(.17,.25,pile+.25*grain(p+81.,.12,scale)-.03*max(edge,0.))*(1.-smoothstep(4.,7.,edge))*smoothstep(1.,3.,inside);
    // It is lit on the side to the sun and dark on the other.
    let side = clamp(1.6*(pile-grain(p+5.+.5*board.sun.xy,.8,scale)-.35*grain(p+.5*board.sun.xy,2.1,scale)),-.22,.16);
    // Towards its edge the land grows back over it, and snow lies all over it in patches.
    let rim = smoothstep(-9.,0.,edge);
    let back = lying(p,select(.38*rim-.3,.22*rim-.06,biome == TUNDRA),scale)*smoothstep(.5,3.,near_+4.*rim);
    let cover = (1.-smoothstep(-.9,.7,edge))*(1.-.9*back);
    let warm = select(vec3(1.),select(vec3(1.24,1.06,.8),vec3(1.16,1.03,.86),spoil),biome == DESERT);
    bed *= warm;
    var c = mix(ground,earth*earth*warm,trampled*(1.-.8*back));
    c = mix(c,bed*bed,cover);
    let rubble = mix(vec3(144.,137.,123.),vec3(108.,98.,87.),f32(spoil))/255.*warm*(1.+.3*speck+side);
    c = mix(c,rubble*rubble,.85*heap*(1.-.3*cover));
    return vec4(c,max(cover,trampled));
}
// Trodden earth under and round a land work, and a cart track from it to the road in the middle of the hex. Where no road
// waits there, the track is lost in the grass.
// The last value is how much of the ground it covers.
fn worn(land: vec3f, p: vec2f, at: vec2f, hex: vec4u, scale: f32) -> vec4f {
    let ways = hex.w;
    let yard = ways>>8u;
    if yard == 0u { return vec4(land,0.); }
    if (ways&TOWN) != 0u { return settled(land,p,at,hex,scale); }
    let turn = (f32(yard&7u)-1.)*1.0471976;
    let q = vec2(cos(turn)*at.x+sin(turn)*at.y,cos(turn)*at.y-sin(turn)*at.x);
    // Its margins are as much smaller than they are written here as the works are (`SIZE` in works.py).
    var own = textureSampleLevel(yards,clamped,q/72.+.5,yard>>3u,0.);
    let kind = u32(own.w*4.25+.5);
    let biome = hex.y&255u;
    let off = own.z*18.214-8.;
    // It wears out before the hex ends, so no yard is cut off straight at the edge.
    let inside = 31.177-max(abs(at.x),.5*abs(at.x)+.8660254*abs(at.y));
    if kind == 2u || kind == 3u {
        // Carts leave by a track that is soon lost in the grass, where no road takes them on.
        let aside = abs(q.x-5.*sin(q.y*.09+f32(yard)));
        let way = (1.-smoothstep(.25,.7,abs(aside-.95)+.5*grain(p,.5,scale)))*(1.-smoothstep(8.,24.,q.y+6.*grain(p,.2,scale)))*step(0.,q.y);
        let cut = dug(land,p,off,own.x*18.214-2.,inside,select(way,0.,(ways&63u) != 0u),kind == 3u,biome,scale);
        // Sand shows through the pale quartz tailings (the lightest spoil in works::WORN).
        if biome == DESERT && kind == 3u && own.y < .1 {
            return vec4(mix(cut.rgb,land,.48),cut.a);
        }
        return cut;
    }
    var ground = land;
    if kind == 1u {
        // In a pasture the earth is bare from the byre to the gate and nowhere else.
        ground = grazed(land,p,off,biome,scale);
        // And where a road comes to its gate.
        if countOneBits(ways&63u) == 1u {
            let to = f32(firstTrailingBit(ways&63u))*1.0471976;
            own.y = min(own.y,(distance(at,25.*vec2(cos(to),sin(to)))+2.)*14./255.);
        }
        own = vec4(own.y,.47,0.,0.);
    }
    let grass = brushed_on(p,vec2(.33,.944),vec2(2.7,.5),.9,41u,scale);
    let rough = 1.7*grain(p,.15,scale)+1.1*grain(p,.5,scale)+.8*grass.shade*grass.cover;
    let trodden = (1.-smoothstep(.6,4.6,own.x*29.377-3.226+2.*rough))*smoothstep(.3,3.6,inside-.9*rough);
    let side = abs(q.x-2.2*sin(q.y*.21+f32(yard)));
    let lost = select(smoothstep(-15.,-1.,q.y+3.*rough),0.,(ways&63u) != 0u);
    let lane = (1.-smoothstep(.9,1.9,max(side,max(q.y+1.,-21.-q.y))+.8*rough))*(1.-lost);
    let ruts = lane*(1.-smoothstep(.13,.4,abs(side-.7)+.16*rough));
    var earth = mix(vec3(196.,184.,156.),vec3(158.,133.,97.),smoothstep(0.,.42,own.y));
    // Dark earth is dark only on grass. On sand, dry plains and snow it takes on the ground's own tone, or it looks burnt.
    let dark = smoothstep(.42,.9,own.y);
    let green = smoothstep(0.,.06,ground.g-ground.r);
    earth = mix(mix(earth,vec3(92.,78.,62.),dark)/255.,sqrt(ground),.5*dark*(1.-green));
    earth *= 1.+.16*grain(p,.46,scale)+.18*grain(p,1.6,scale)+.07*grass.shade*grass.cover;
    var cover = max(trodden,.8*lane);
    if kind == 4u {
        // Chips at the saw, leached earth at the vats and oil round the well, worn through to the land between them.
        let edge = max(off + 11.*grain(p,.06,scale) + 4.*rough, 2.-inside + rough);
        let bare = (1.-smoothstep(-3.,2.,edge))*(1.-lying(p,select(-.32,-.06,biome == TUNDRA),scale));
        cover = max(cover,bare);
        earth = mix(earth,sqrt(land),select(.24,.48,biome == DESERT || biome == TUNDRA));
        if biome == DESERT { earth *= 1.-.25*dark*trodden; }
    }
    return vec4(mix(ground,pow(earth,vec3(2.2)),.86*cover)*(1.-.24*ruts),cover);
}
// The ground of a pillaged land work, burnt round what stood there and through its pen. The land shows through the char. Flames ran
// out from it before the wind in tongues, and past them the grass is only singed. The char is nearly grey: a country's red or yellow
// over a brown one makes it mud.
fn burnt(ground: vec3f, p: vec2f, at: vec2f, hex: vec4u, scale: f32) -> vec3f {
    let yard = hex.w>>8u;
    if yard == 0u { return ground; }
    let turn = (f32(yard&7u)-1.)*1.0471976;
    let q = vec2(cos(turn)*at.x+sin(turn)*at.y,cos(turn)*at.y-sin(turn)*at.x);
    // A farm's fields burn with it.
    var field = select(1e3,length(at)-20.,tilled(hex));
    let own = textureSampleLevel(yards,clamped,q/72.+.5,yard>>3u,0.);
    // The fire ran over a pasture, or the floor of a mine or a quarry, in patches.
    if own.w > .1 { field = max(own.z*18.214+1.,5.-34.*grain(p+31.,.075,scale)); }
    let off = min(own.x*29.377-5.226,field);
    // It goes out before the hex ends, so no burn is cut off straight at a side.
    let inside = 31.177-max(abs(at.x),.5*abs(at.x)+.8660254*abs(at.y));
    let far = max(off,14.-2.2*inside);
    let grass = brushed_on(p,vec2(.33,.944),vec2(2.7,.5),.9,41u,scale);
    let blades = grass.shade*grass.cover;
    let tongues = grain(vec2(.94*p.x-.34*p.y,.3*(.34*p.x+.94*p.y)),.27,scale);
    let edge = far+7.*tongues+4.*grain(p,.12,scale)+2.*grain(p,.5,scale)+1.2*blades;
    let within = smoothstep(0.,1.5,inside);
    let singed = (1.-smoothstep(6.5,12.5,edge))*within;
    let black = (1.-smoothstep(4.5,8.,edge))*within;
    var c = sqrt(ground);
    let soot = .4*mix(vec3(dot(c,vec3(.3,.6,.1))),c,.3);
    c = mix(c,c*vec3(.78,.72,.62),.8*singed);
    let char_ = mix(soot,vec3(48.,44.,42.)/255.,.5)*(1.+.3*grain(p,.4,scale)+.25*grain(p,1.4,scale)+.16*blades);
    c = mix(c,char_,(.88+.5*min(grain(p.yx,.16,scale),.1))*black);
    // Pale ash has settled here and there.
    let ash = smoothstep(.12,.3,grain(p,.21,scale)+.35*grain(p,.8,scale))*black;
    c = mix(c,vec3(138.,132.,125.)/255.,.25*ash);
    return c*c;
}
// The ground of a town: beaten earth round the houses and along the lanes between them, or paving in later ages. It has no
// edge of its own: it gives out in tongues, and grass grows through it wherever nobody walks. `near_` is 1 for its look from close
// by, where the houses have yards and awnings between them (close.rs): it is trodden bare there, and shows more of its stones.
// The last value is how far it covers the ground.
fn beaten(ground: vec3f, p: vec2f, own: vec4f, hex: vec4u, scale: f32, near_: f32) -> vec4f {
    let town = hex.w;
    // The kept paint is seen a little blurred, and this never is: its finest strokes need more pixels before they show.
    let calm = scale*mix(1.,.45,near_);
    let loose = 2.6*grain(p,.11,scale)+1.7*grain(p,.4,scale)+.8*grain(p,1.3,calm);
    let far = own.x*18.214-2.;
    // Whatever the grass does, nobody has walked here.
    if far+mix(1.5,1.1,near_)*(loose-.91)-1.5*near_ > 3.41 { return vec4(0.); }
    let grass = brushed_on(p,vec2(.33,.944),vec2(2.7,.5),.9,41u,scale);
    let rough = loose+.9*grass.shade*grass.cover;
    let trodden = 1.-smoothstep(-.6,3.4,far+mix(1.5,1.1,near_)*rough-1.5*near_);
    // In an early town people walk on dry earth, a little lighter than the ground beside it (`worn::walked`).
    let early = (hex.x&EARLY) != 0u;
    let path = select(0.,1.-smoothstep(.22,.34,own.y+.03*grain(p,.8,calm)),early);
    var earth = mix(vec3(198.,186.,158.),vec3(150.,126.,94.),smoothstep(.2,.68,select(own.y,max(own.y,.49),early)))/255.;
    earth = mix(earth,vec3(150.,147.,139.)/255.,smoothstep(.86,.95,own.y));
    // It takes on a little of the land it lies on, so that a town in the desert is sandy and one in the snow is pale.
    earth = mix(mix(earth,vec3(186.,157.,116.)/255.,path),sqrt(ground),.22-.16*path);
    let stone = stones(p,scale);
    earth *= 1.+.17*grain(p,.3,scale)+.15*grain(p,1.6,calm)+.07*grass.shade*grass.cover;
    earth = mix(earth,mix(vec3(140.,135.,124.),vec3(196.,190.,176.),stone.z)/255.*(1.+.22*stone.y),mix(.6,.85,near_)*(1.-.6*path)*stone.x);
    // A Classical yard reserves the second channel's zero for the forum plan.
    if own.y < .001 && own.w > .01 {
        let slab = slabs(p*.23,scale*2.);
        let rim = 1.-smoothstep(.42,.64,own.w+.11*loose);
        let marble = vec3(.91,.855,.75)*(.80+.19*slab.x+.09*slab.y-.18*rim);
        earth = mix(earth,marble,smoothstep(.12,.52,own.w+.1*rough));
    }
    if near_ > 0. {
        // The open ways are paved (`Plan::paved`), worn bare in places. It shows once a stone is a few pixels wide.
        let worn_ = smoothstep(-.35,.25,grain(p,.19,scale)+.5*grain(p,.7,scale)+.1);
        let paved = select(own.w,0.,(town&WALLED) == 0u && own.z < .999)*worn_*smoothstep(4.,8.,scale);
        if paved > 0. {
            let slab = slabs(p,scale);
            earth *= mix(1.,mix(.88,mix(1.,1.08,slab.y),slab.x),paved);
        }
        // It is browner than the ground that shows from further off, so that pale walls and awnings stand out from it, but lighter
        // than that alone would make it: much more stands here by now, and throws a shadow.
        earth = 1.12*pow(earth,vec3(1.5));
    }
    return vec4(pow(earth,vec3(2.2)),trodden);
}
const COBBLES = 128u;
fn street(own: vec4f) -> f32 { return (128.-255.*own.w)/48.; }
// A few stones remain among the wheel tracks at an open entrance.
// The same broken edge controls the road on the page and the close-up paving.
fn missing(own: vec4f, hex: vec4u) -> f32 {
    if (hex.w&WALLED) != 0u { return 0.; }
    return 1.-smoothstep(.03,.38,own.y);
}
fn street_cover(own: vec4f, hex: vec4u, p: vec2f, scale: f32) -> f32 {
    if (hex.x&COBBLES) == 0u { return 0.; }
    let end = missing(own,hex);
    var cover = 1.-smoothstep(.32,1.13,street(own));
    if end > 0. && cover > 0. {
        let chips = grain(p,.91,scale)+.54*grain(p,.47,scale);
        cover *= 1.-smoothstep(.12,.88,end+.98*chips);
    }
    return cover;
}
// The yard fades into grass. Street edges have a narrow gutter and a worn lip.
// The same outline goes on the ground page and under the finer stones close by.
fn cobbled(ground: vec3f, p: vec2f, own: vec4f, hex: vec4u, scale: f32, near_: f32) -> vec4f {
    let far = own.x*18.214-2.;
    if far > 5. { return vec4(0.); }
    let calm = scale*mix(1.,.55,near_);
    let dust = grain(p,.32,scale);
    let grit = grain(p,1.3,calm);
    let loose = 1.8*grain(p,.11,scale)+dust+.55*grit;
    let yard = 1.-smoothstep(.15,3.1,far+loose-.25*near_);
    let edge = street(own)+.49*dust+.31*grit;
    let pixel = .06+.55/scale;
    let paving = 1.-smoothstep(-pixel,pixel,edge);
    var earth = vec3(151.,125.,94.)/255.;
    earth = mix(earth,sqrt(ground),.15)*(1.+.11*dust+.12*grit);
    if near_ > 0. && paving < 1. {
        let stone = stones(p,scale);
        earth *= 1.+stone.x*(.12+.17*stone.y);
    }
    if edge < .62+pixel {
        let gutter = 1.-smoothstep(.23-pixel,.49+pixel,abs(edge-.22));
        let enclosed = (hex.w&WALLED) != 0u;
        if enclosed { earth *= 1.-.23*gutter; }
        var flags = mix(vec3(190.,178.,155.),vec3(202.,191.,168.),smoothstep(1.7,2.6,-edge))/255.;
        let margin = smoothstep(-1.85,-.05,edge);
        flags *= 1.04+.088*dust+.09*grit-.12*margin;
        let detail = smoothstep(2.2,5.8,scale);
        if near_ > 0. && detail > 0. && paving > 0. {
            let slab = slabs(p*.66,scale/.66);
            let joint = mix(.80*flags,.83*earth,margin);
            let face = flags*(1.025+.16*slab.y);
            flags = mix(flags,mix(joint,face,slab.x),detail);
        }
        earth = mix(earth,flags,paving);
    }
    return vec4(pow(earth,vec3(2.2)),max(yard,paving));
}
// How deep a place lies in the nearest garden of a village (`Plan::village_ground`), less than 0 outside.
fn in_garden(at: vec2f, town: u32) -> f32 {
    // A walled town keeps its Walls there.
    if (town&WALLED) != 0u { return -4.; }
    return 4.-7.96875*textureSampleLevel(yards,clamped,at/ROUND+.5,YARDS+(town>>8u)-1u,0.).z;
}
// One bed of a crop, in rows, with an uneven edge.
fn gardened(ground: vec3f, p: vec2f, at: vec2f, town: u32, scale: f32) -> vec3f {
    let deep = in_garden(at+.6*vec2(grain(p,.2,scale),grain(p.yx,.2,scale)),town);
    if deep < -1. { return ground; }
    let spot = vec2i(floor((at/ROUND+.5)*vec2f(textureDimensions(yards))));
    let kind = u32(round(255.*textureLoad(yards,spot,YARDS+(town>>8u)-1u,0).w));
    let a = f32(kind>>3u)*.09817477;
    let side = vec2(-sin(a),cos(a));
    let inside = deep+.5*grain(p,.5,scale);
    let bed = planted(p,dot(at,side),side,crop_at(2u+(kind&7u)),max(inside,0.)+.6,5.,false,scale);
    return mix(ground,pow(max(bed,vec3(0.)),vec3(2.2)),.95*smoothstep(-.6,.3,inside));
}
// The last value keeps the dirt road off the paving, including beyond a hex side.
fn settled(ground: vec3f, p: vec2f, at: vec2f, hex: vec4u, scale: f32) -> vec4f {
    let yard = textureSampleLevel(yards,clamped,at/ROUND+.5,YARDS+(hex.w>>8u)-1u,0.);
    if (hex.x&COBBLES) == 0u {
        let own = beaten(ground,p,yard,hex,scale,0.);
        let forum = select(0.,smoothstep(.05,.7,yard.w),yard.y < .001);
        return vec4(gardened(mix(ground*(1.-.16*own.a*(1.-own.a)*4.),own.rgb,.9*own.a),p,at,hex.w,scale),forum);
    }
    let own = cobbled(ground,p,yard,hex,scale,0.);
    let earth = mix(ground*(1.-.16*own.a*(1.-own.a)*4.),own.rgb,.96*own.a);
    return vec4(earth,street_cover(yard,hex,p,scale));
}
// How near a place is, as `close.rs` counts it for the houses, and between which two the ground of a town turns to its look from
// close by. It is laid over the kept paint anew in every frame, since that is painted once for a whole range of zooms: the
// change would come at one blow, and show at play zoom too.
const NEAR = vec2f(1.6,2.8);
fn nearness(p: vec3f) -> f32 {
    let pixels = board.reach.w/distance(board.eye,p);
    return min(min(pixels/board.near.y,pixels*(1.6/1.8)),board.near.x);
}
// `paint`, the square root of a colour as it is kept, with that look on it. Roads, water and its banks keep their own. Where a
// large town goes on into the next hex the look has worn off.
fn lived_in(paint: vec4f, p: vec2f, at: vec2f, hex: vec4u, road: Course, edge: f32, scale: f32, near_: f32) -> vec3f {
    var share = near_*(1.-smoothstep(27.,31.,edge))*(1.-smoothstep(0.,.05,paint.a));
    var yard = vec4f(0.);
    if (hex.x&COBBLES) != 0u { yard = textureSampleLevel(yards,clamped,at/ROUND+.5,YARDS+(hex.w>>8u)-1u,0.); }
    share *= 1.-road.on*(1.-smoothstep(road.half_+.8,road.half_+3.4,road.way))*(1.-street_cover(yard,hex,p,scale));
    let here = shore_at(p);
    share *= smoothstep(1.,4.,here.inland);
    if here.half_width > 0. { share *= smoothstep(1.,3.5,from_river(here,half_river(here))); }
    if share <= 0. { return paint.rgb; }
    var own: vec4f;
    if (hex.x&COBBLES) != 0u { own = cobbled(paint.rgb*paint.rgb,p,yard,hex,scale,1.); }
    else {
        yard = textureSampleLevel(yards,clamped,at/ROUND+.5,YARDS+(hex.w>>8u)-1u,0.);
        own = beaten(paint.rgb*paint.rgb,p,yard,hex,scale,1.);
    }
    // It goes out of sight with the land round it.
    let earth = remembered(own.rgb,p,in_sight(p),0.,scale);
    // A garden keeps its own look.
    share *= 1.-smoothstep(-.8,.1,in_garden(at,hex.w));
    return mix(paint.rgb,sqrt(earth),.97*share*own.a);
}
fn lay_at(p: vec2f, scale: f32) -> vec4f {
    let e = 1./(scale*vec2f(textureDimensions(lay)));
    let s = textureSampleGrad(lay,clamped,(p+MARGIN)/vec2f(textureDimensions(lay)),vec2(e.x,0.),vec2(0.,e.y));
    return vec4(normalize(s.xyz*2.-1.),s.w);
}
fn hatched(p: vec2f, scale: f32) -> f32 {
    let across = abs(fract((p.x+p.y)/8.+.5)-.5)*8.*.70711;
    return clamp((.32-across)*scale+.5,0.,min(1.,.64*scale));
}

// ---- the paint: brush strokes over the painted map's own grounds. Colours here are
// the screen's own, as they are mixed on a palette; `painted` turns them to light at the end.
fn toss(cell: vec2i, salt: u32) -> vec4f {
    var h = u32(cell.x)*374761393u+u32(cell.y)*668265263u+salt*2246822519u;
    h = (h^(h>>13u))*1274126177u;
    let k = vec4u(h,h*1597334677u,h*3812015801u,h*958282723u);
    return vec4f((k^(k>>vec4u(15u)))>>vec4u(8u))/16777216.;
}
// The ground by weight: plains, grassland, desert, tundra. Then how much is wood, how much hills and how much mountains, and
// how much of those stands in high ranges.
struct Grounds { biome: vec4f, wood: f32, hills: f32, peaks: f32, ranged: f32 }
fn grounds_at(p0: vec2f, scale: f32) -> Grounds {
    // The borders between grounds wander, by 13 units at most, so that the middle of a hex always shows its own.
    let bend = 48.*vec2(grain(p0,.026,scale),grain(p0.yx+vec2(40.,7.),.026,scale))
        +10.*vec2(grain(p0,.09,scale),grain(p0.yx,.1,scale));
    let p = p0+bend*min(1.,13./max(length(bend),.001));
    let row = i32(floor(p.y/DOWN));
    var out: Grounds;
    var all_ = 0.;
    var raised_ = 0.;
    for (var r = row; r <= row+1; r++) {
        let col = i32(floor(p.x/ACROSS-.5*f32(r&1)));
        for (var c = col; c <= col+1; c++) {
            let hex = hex_at(vec2(c,r));
            let ground = hex.y&255u;
            if ground > 3u { continue; }
            let d = distance(p,middle(vec2(c,r)));
            // They melt into each other over a third of a hex, so that a desert or a snowfield does not trace its hexes. Any
            // wider, and the hexes this loop leaves out would be missed.
            let k = exp(-.0013*d*d)+1e-9;
            out.biome[ground] += k;
            out.wood += k*f32((hex.z&3u) == WOOD);
            all_ += k;
            // Hills and mountains keep to their own hexes. Spread as wide, a hill loses the dark round its foot, and looks
            // like a pit.
            let own = exp(-.0038*d*d)+1e-9;
            out.hills += own*f32((hex.z&3u) == HILLS);
            if (hex.z&3u) == PEAKS {
                out.peaks += own;
                out.ranged += own*f32((hex.x&RANGE) != 0u);
            }
            raised_ += own;
        }
    }
    // Where two grounds meet they lie in patches and tongues, snow in the hollows and sand in drifts, rather than fade evenly.
    // At the middle of a hex its own ground outweighs any other a hundred times, so no patch reaches there.
    let ragged = clamp(2.6*grain(p0+vec2(57.,31.),.017,scale)+2.2*grain(p0+vec2(17.,203.),.045,scale)+1.4*grain(p0.yx+vec2(91.,5.),.13,scale),-1.3,1.3);
    let w = pow(out.biome/max(all_,1e-9)*exp(ragged*vec4(-.6,-.6,.9,1.)),vec4(1.4,1.9,1.4,1.9));
    // A spit of land in the sea, with no known land near it, is dry plains. Without a ground it would be black.
    out.biome = select(w/max(dot(w,vec4(1.)),1e-9),vec4(1.,0.,0.,0.),all_ == 0.);
    out.wood = smoothstep(.35,.75,out.wood/max(all_,1e-9));
    out.hills /= max(raised_,1e-9);
    out.ranged /= max(out.peaks,1e-9);
    out.peaks /= max(raised_,1e-9);
    // A Hill beside a high range keeps the stone of its own ledges (`hill` in `land`).
    out.ranged *= smoothstep(0.,.3,out.peaks);
    return out;
}
fn double(a: vec2f) -> vec2f { return vec2(a.x*a.x-a.y*a.y,2.*a.x*a.y); }
fn half_turn(a: vec2f) -> vec2f {
    let h = vec2(length(a)+a.x,a.y);
    return select(normalize(h),vec2(0.,1.),dot(h,h) < 1e-6);
}
// Strokes that follow one another along `way`, each one flat colour with a round start and a ragged end, `size` its
// length and width in map units. What lies on top here: the way to its middle, its shade, how much it covers, and the
// light on its raised paint.
struct Stroke { away: vec2f, shade: f32, cover: f32, light: f32 }
const CELL = 2.9;
fn brushed_on(p: vec2f, way: vec2f, size: vec2f, scatter: f32, salt: u32, scale: f32) -> Stroke {
    let home = vec2i(floor(p/CELL));
    let soft = clamp(1.6/(size.y*scale),.12,1.);
    // How far off, across the map and down it, the middle of a stroke can lie and still reach this place. Most cells round it
    // hold none that do, and are left out before anything of theirs is worked out.
    let along = .601*size.x;
    let beside = .501*(1.+soft)*size.y;
    let turned = abs(way)+scatter*abs(way.yx);
    let reach = along*turned+beside*turned.yx;
    let first = max(vec2i(floor((p-reach)/CELL)),home-1);
    let last = min(vec2i(floor((p+reach)/CELL)),home+1);
    var out: Stroke;
    var all_ = 1e-6;
    for (var layer = 0u; layer < 3u; layer++) { for (var j = first.y; j <= last.y; j++) { for (var i = first.x; i <= last.x; i++) {
        let cell = vec2(i,j);
        let r = toss(cell,salt+layer);
        let off = (vec2f(cell)+r.xy)*CELL-p;
        let lean = (r.z-.5)*2.*scatter;
        let a = way+vec2(-way.y,way.x)*lean;
        let u = -2.*dot(off,a)/size.x;
        let v = 2.*dot(off,vec2(a.y,-a.x))/size.y;
        if abs(u) > 1.2 || abs(v) > 1.+soft { continue; }
        // The bristles leave streaks, and lift one by one at the end.
        let bristle = fract(sin(floor(v*2.5+r.w*40.)*12.9898+r.x*78.2)*43758.547);
        let end = 1.-.42*bristle;
        let start = -sqrt(max(1.-v*v*.8,.04));
        let cover = (1.-smoothstep(1.-soft,1.+soft*.3,abs(v)))*smoothstep(start-.1,start+.1,u)*(1.-smoothstep(end-.14,end+.14,u))
            *(.62+.38*r.w)*(1.-.4*bristle*smoothstep(1.5,3.,size.y*scale));
        let w = cover*exp2(7.*fract(r.w*7.3+r.z*3.1));
        out.away += w*off;
        out.shade += w*(fract(r.w*13.7)-.5)*2.;
        out.light += w*v*dot(vec2(a.y,-a.x),board.sun.xy);
        out.cover += cover;
        all_ += w;
    } } }
    out.away /= all_;
    out.shade /= all_;
    out.light = out.light/all_*(1.-soft*.7);
    out.cover = min(out.cover,1.);
    return out;
}
// One of the paintings, round a colour of our own.
fn toned(p: vec2f, layer: i32, scale: f32, mean: vec3f, own: vec3f, contrast: f32) -> vec3f {
    return own/255.*(1.+contrast*(pow(painting(p,420.,layer,scale).rgb,vec3(1./2.2))/mean-1.));
}

// The plots of all farms are one patchwork over the whole map, so fields run on from farm to farm: one plot to each oblong
// of a grid that lies askew to the hexes, its middle somewhere in the oblong (`plot` in growth.rs plants hedges between).
const OBLONG = vec2f(22.,14.);
const STRAY = .8;
const ASKEW = vec2f(.92106,.38942);
fn tilled(hex: vec4u) -> bool { return ((hex.z>>2u)&3u) == 1u || ((hex.z>>2u)&3u) == 2u; }
// How far inside the farmland a place of a farm lies, up to `RAGGED`, `at` from its hex's middle. A side shared with another
// farm the seat knows is no edge. Corners are round (`deep` in growth.rs).
const RAGGED = 14.;
fn deep_in_farmland(at: vec2f, hex: vec2i) -> f32 {
    var sum = 0.;
    for (var e = 0; e < 6; e++) {
        let d = vec2(cos(f32(e)*1.0471976),sin(f32(e)*1.0471976));
        let near_by = 1.-(31.176915-dot(at,d))/RAGGED;
        if near_by <= 0. { continue; }
        let next = middle(hex)+d*ACROSS;
        let row = i32(round(next.y/DOWN));
        if !tilled(hex_at(vec2(i32(round(next.x/ACROSS-.5*f32(row&1))),row))) { sum += near_by*near_by; }
    }
    return RAGGED*(1.-sqrt(sum));
}
// Whether the farm nearest a plot's middle is watered: the whole plot is, whichever hexes it lies on.
fn plot_watered(p: vec2f, own: bool) -> bool {
    let row = i32(floor(p.y/DOWN));
    var least = 1e9;
    var out = own;
    for (var r = row; r <= row+1; r++) {
        let col = i32(floor(p.x/ACROSS-.5*f32(r&1)));
        for (var c = col; c <= col+1; c++) {
            let hex = hex_at(vec2(c,r));
            let d = distance(p,middle(vec2(c,r)));
            if d < least && tilled(hex) { least = d; out = ((hex.z>>2u)&3u) == 2u; }
        }
    }
    return out;
}
// `sways` is how much of a gust it shows (crops.wgsl).
struct Farm { color: vec3f, cover: f32, way: vec2f, sways: f32 }
fn farmed(p: vec2f, hex: vec2i, own_water: bool, scale: f32) -> Farm {
    let bent = p+1.1*vec2(grain(p,.08,scale),grain(p.yx,.08,scale));
    let q = vec2(dot(bent,ASKEW),dot(bent,vec2(-ASKEW.y,ASKEW.x)))/OBLONG;
    let home = vec2i(floor(q));
    var one = 1e9;
    var two = 1e9;
    var plot = home;
    var off = vec2(0.);
    var other = vec2(0.);
    for (var k = 0; k < 9; k++) {
        let cell = home+vec2(k%3-1,k/3-1);
        let away = q-(vec2f(cell)+.5+STRAY*(toss(cell,77u).xy-.5));
        let d = length(away);
        if d < one { two = one; other = off; one = d; plot = cell; off = away; }
        else if d < two { two = d; other = away; }
    }
    // Twice as far as the next plot lies.
    let bank = (two*two-one*one)/length((other-off)/OBLONG);
    let own = toss(plot,78u);
    let crop = crop_at(u32(own.x*11.));
    let mid = (q-off)*OBLONG;
    let watered = plot_watered(vec2(dot(mid,vec2(ASKEW.x,-ASKEW.y)),dot(mid,ASKEW.yx)),own_water);
    let a = own.y*3.1415927;
    let way = vec2(cos(a),sin(a));
    let side = vec2(-way.y,way.x);
    let there = vec2(dot(off*OBLONG,vec2(ASKEW.x,-ASKEW.y)),dot(off*OBLONG,ASKEW.yx));
    let across = dot(there,side)+1.8*sin(.061*dot(there,way)+6.*own.z);
    var out: Farm;
    out.way = way;
    // One margin for the whole farm. Let it wander across plot boundaries
    // without cutting a gap between them. The last rows end in rough grass.
    let deep = deep_in_farmland(p-middle(hex),hex);
    let rough = 3.8*grain(p,.073,scale)+1.6*grain(p,.27,scale);
    let room = deep+rough-1.6;
    let planted_area = smoothstep(.2,2.8,deep)*smoothstep(-1.6,4.6,room);
    out.color = planted(p,across,side,crop,bank,room,watered,scale);
    out.cover = .91*planted_area;
    out.sways = crop.sway*smoothstep(1.4,3.2,bank)*planted_area*smoothstep(.4,3.8,room);
    return out;
}

// The lie of the land under the paint: how far a place stands over what is near it, in hexes.
fn standing(p: vec2f) -> f32 {
    var round_ = 0.;
    for (var k = 0; k < 6; k++) {
        let a = f32(k)*1.0471976;
        round_ += height_at(p+3.4*vec2(cos(a),sin(a)))+height_at(p+1.7*vec2(sin(a),cos(a)));
    }
    return (height_at(p)-round_/12.)/36.;
}

// The same for whole hills and mountains: how far a place stands over the land round it, in map units.
fn raised(p: vec2f) -> f32 {
    var round_ = 0.;
    for (var k = 0; k < 8; k++) {
        let a = f32(k)*.7853982;
        round_ += height_at(p+17.*vec2(cos(a),sin(a)))+height_at(p+9.*vec2(cos(a+.39),sin(a+.39)));
    }
    return height_at(p)-round_/16.;
}

// How much of a place is painted as bare rock. `risen` is the last part of its lie: half of its rock and snow together.
fn stony(p: vec2f, risen: f32, scale: f32) -> f32 {
    return smoothstep(.10,.46,risen*2.+(.24*grain(p,.35,scale)+.1*grain(p,.9,scale))*smoothstep(0.,.06,risen));
}

// Dry land, in the screen's own colours. The last value is how much of a gust its crops show.
fn land(p: vec2f, hex: vec2i, info: vec4u, lie: vec4f, inland: f32, scale: f32) -> vec4f {
    let here = grounds_at(p,scale);
    let steep = length(lie.xy)/max(lie.z,.05);
    let rock = stony(p,lie.w,scale);
    // Neighbouring strokes follow each other: one slow bend for the whole country, and straight down any slope.
    let angle = -.75-2.6*(grain(p,.021,scale)+.45*grain(p.yx,.045,scale));
    let lumps = lumps_at(p,scale);
    let dunes = vec2(.40776,.91309);
    var way = double(vec2(cos(angle),sin(angle)));
    // In grass they turn from patch to patch, down the lumps of the ground.
    let turf = here.biome.x+here.biome.y;
    let own = 5.*grain(p.yx+vec2(27.,63.),.052,scale);
    way = mix(way,double(vec2(cos(own),sin(own))),.55*turf);
    way += .9*turf*smoothstep(.05,.5,length(lumps.fall))*double(lumps.fall/max(length(lumps.fall),1e-4));
    way = mix(way,double(dunes),here.biome.z);
    let down = lie.xy/max(length(lie.xy),1e-4);
    way = mix(way,double(down),smoothstep(.12,.45,steep*(1.+1.5*here.hills+2.*rock)));
    var farm: Farm;
    let field = (info.z>>2u)&3u;
    let farmland = tilled(info);
    if farmland {
        farm = farmed(p,hex,field == 2u,scale);
        way = mix(way,double(farm.way),step(.5,farm.cover));
    }
    let dir = half_turn(way);
    let b = here.biome;
    let bare = 1.-rock;
    let size = mix(vec2(3.1,.85)*b.x+vec2(3.4,1.2)*b.y+vec2(4.0,1.35)*b.z+vec2(2.7,1.6)*b.w,vec2(3.1,.8),max(rock,.6*farm.cover))
        // Seen from above they are short on steep stone, or they would be long streaks from the side.
        *mix(vec2(1.),vec2(.75,.8),rock*smoothstep(.5,1.3,steep));
    // On bare rock the strokes that lie under the others hardly show.
    var under: Stroke;
    if rock < 1. { under = brushed_on(p,dir,size*vec2(1.,1.35),.15,1u,scale); }
    var over = brushed_on(p,dir,size,.15,9u,scale);
    // From far off the strokes are too fine to be strokes, and melt into the color they lie on.
    let close = smoothstep(.8,2.5,scale);
    under.cover *= close;
    over.cover *= close;
    under.shade *= close;
    // Each stroke is the colour of the ground under its own middle, so where grounds meet they meet stroke by stroke.
    let q = p+mix(under.away*under.cover,over.away,over.cover*.8);
    // Along a border each stroke strays a little, and the two grounds interlock.
    var g = here;
    if rock < 1. { g = grounds_at(q+4.5*vec2(over.shade,under.shade),scale); }
    // Bare rock covers it all.
    var c = vec3f(0.);
    if rock < 1. {
        let near_water = shore_at(q);
        let wet = max(select(0.,1.-smoothstep(1.,9.,from_river(near_water,half_river(near_water))),near_water.half_width > 0.),
            .35*(1.-smoothstep(9.,15.5,near_water.inland)));
        if g.biome.x+g.biome.y > 0. { c = (g.biome.x+g.biome.y)*covered(q,g,wet,steep,lumps,scale); }
        if g.biome.z > 0. {
            // Long low dunes: a pale crest, then the steep side away from the wind. They crowd here and spread there, and
            // between the fields of them the sand lies bare, so that no two hexes have the same.
            let phase = fract(dot(q,vec2(.91309,-.40776))/27.+2.6*grain(q,.012,scale)+1.1*grain(q,.031,scale));
            let field_ = smoothstep(-.14,.12,grain(q.yx+vec2(23.,91.),.0135,scale));
            let sand = toned(q,2,scale,vec3(.909,.829,.636),vec3(214.,201.,168.),1.);
            let lee = smoothstep(.74,.80,phase)*(1.-smoothstep(.90,1.,phase));
            let crest = smoothstep(.50,.74,phase)*step(phase,.74);
            let floor_ = parched(sand,q,field_*max(lee,crest),g.hills,lumps,scale);
            c += g.biome.z*mix(mix(floor_,vec3(190.,166.,128.)/255.,.60*lee*field_),vec3(224.,206.,166.)/255.,.55*crest*field_);
        }
        if g.biome.w > 0. {
            let frost = smoothstep(.02,.24,grain(q,.066,scale)+.4*grain(q,.14,scale));
            let moss = smoothstep(.03,.24,grain(q.yx,.082,scale))*(1.-frost);
            let cold = toned(q,3,scale,vec3(.785,.809,.777),vec3(182.,189.,180.),1.);
            // Low drifts across the wind, here and there: a pale side to the sun, then a short blue one away from it.
            let phase = fract(dot(q,vec2(.883,-.469))/20.+.8*grain(q,.027,scale)+.28*grain(q,.07,scale));
            let some = .55*smoothstep(-.08,.20,grain(q.yx,.036,scale)+.4*grain(q,.09,scale));
            let crest = smoothstep(.25,.66,phase)*(1.-smoothstep(.66,.74,phase));
            let lee = smoothstep(.66,.78,phase)*(1.-smoothstep(.80,1.,phase));
            let frozen = mix(mix(cold,vec3(204.,211.,205.)/255.,.40*frost),vec3(158.,164.,142.)/255.,.38*moss);
            let snow = mix(mix(frozen,vec3(224.,228.,222.)/255.,some*crest),vec3(146.,160.,168.)/255.,some*lee);
            // Round its edge the snow thins to brown and green heath, so that one cold hex lies in the land and not on it.
            let heath = mix(vec3(150.,148.,112.),vec3(130.,140.,108.),smoothstep(-.2,.2,grain(q,.05,scale)))/255.*(1.+.2*lumps.fine);
            let thin = 1.-smoothstep(.75,.9995,g.biome.w-.10*frost*(1.-g.biome.w));
            let bared = max(thin*smoothstep(-.30,.12,grain(q,.09,scale)+.5*grain(q,.24,scale)+.55*(thin-.4)),.5*moss*smoothstep(.0,.3,grain(q,.03,scale)));
            c += g.biome.w*mix(snow,heath,bared);
        }
    }
    let facing = dot(lie.xyz,board.sun);
    // A hill is pale on top and dark round its foot, whichever side it is seen from. With the sun behind the viewer, light
    // alone makes a rise look like a hollow.
    var over_ = 0.;
    if g.hills > 0. && rock < 1. { over_ = raised(q); }
    let foot = smoothstep(.4,4.,-over_)*g.hills;
    let crown = smoothstep(.6,5.,over_)*max(g.hills,g.peaks);
    let rise = smoothstep(.03,.22,steep)*g.hills*bare;
    if rise > 0. {
        // Sand slips to a sharp edge on the side away from the wind and the sun, as its dunes do.
        let lit_ = facing+mix(.2,.07,b.z)*grain(q,.13,scale);
        let away = 1.-mix(smoothstep(.36,.52,lit_),smoothstep(.43,.48,lit_),b.z);
        let shadow_ = mix(.45,.8,b.z)*away+.68*foot;
        let crest = .4*smoothstep(.72,.84,lit_)+.8*crown;
        var h = c;
        // Each biome's hills stay covered by its own ground, with a warm lit brow and a deeper lee slope.
        // The turf's own colour, only darker and lighter: a grey hill looks like a boulder.
        h *= mix(vec3(1.),vec3(.70,.76,.72),.62*shadow_*(b.x+b.y));
        h *= 1.+.17*crest*(b.x+b.y);
        h = mix(h,vec3(152.,122.,82.)/255.,.56*shadow_*b.z);
        let brink = smoothstep(.46,.50,lit_)*(1.-smoothstep(.53,.68,lit_))*crown;
        h = mix(h,vec3(232.,217.,182.)/255.,(.30*crest+.45*brink)*b.z);
        h = mix(h,vec3(144.,152.,148.)/255.,.45*shadow_*b.w);
        h = mix(h,vec3(212.,218.,214.)/255.,.30*crest*b.w);
        // Bare sand hills are of redder earth, as the gravel is on the flat.
        h *= mix(vec3(1.),vec3(1.015,.98,.94),b.z);
        h = weathered(h,q,down,steep,b,lumps,scale);
        c = mix(c,h,rise);
    }
    c *= 1.-.27*foot*vec3(1.,.94,.82);
    if farmland { c = mix(c,farm.color,farm.cover); }
    let boulder = smoothstep(.55,.7,lie.w);
    let sea_cliff = (1.-smoothstep(5.,8.,inland))*(1.-boulder);
    let shade = facing+.24*grain(q,.27,scale)+.12*grain(q,.8,scale);
    if rock > 0. {
        let s = crag(p,lie,facing,over.shade,b,here.ranged,sea_cliff,scale);
        // Rocks at a river's source on a Hill take the stone of its own ground, and carry no snow. That goes by the hex
        // itself, or the side of a mountain by a Hill turns grey.
        let stone = mat3x3f(vec3(99.,101.,94.),vec3(127.,129.,118.),vec3(151.,153.,139.))*(b.x+b.y)
            +mat3x3f(vec3(120.,96.,72.),vec3(160.,130.,98.),vec3(188.,158.,122.))*b.z
            +mat3x3f(vec3(132.,135.,133.),vec3(158.,161.,158.),vec3(182.,185.,181.))*b.w;
        let low = mix(mix(stone[0],stone[1],smoothstep(.34,.42,shade)),stone[2],smoothstep(.82,.92,shade))/255.;
        // The ledges on a Hill are of the same beds as a mountain, in the warm colour of its ground; sea cliffs keep scanned rock.
        let ledge = mix(s,low,.35)*mix(vec3(1.05,1.01,.94)*mix(1.,.86,b.z),vec3(1.),b.w);
        let hill = mix(ledge,low,boulder);
        c = mix(c,mix(s,hill,f32((info.z&3u) == HILLS)*(1.-smoothstep(0.,.3,here.peaks))*(1.-sea_cliff)),rock);
    }
    // Dark strokes under, then own colour and pale ones over them, each with a little of its own.
    let bold = mix(.095*(b.x+b.y)+.03*b.z+.065*b.w,.07,rock)*(1.-.5*farm.cover);
    let deep = smoothstep(.35,.9,abs(over.shade))*sign(over.shade);
    c *= 1.-.09*under.cover*mix(1.,.3,b.z)*bare+.05*under.shade;
    c *= 1.+over.cover*(1.-.7*rock*sea_cliff)*(bold*deep+.02*over.shade+mix(.07,.2,rock)*over.light);
    // The lumps of the ground catch the light, less under a crop.
    c *= 1.+clamp(lumps.light*mix(1.,.55,b.z),-.32,.30)*bare*(1.-.8*farm.cover);
    // Hollows go dark and warm, ridges catch the light.
    let stand = standing(p);
    let hollow = .42*smoothstep(0.,.030,-stand)*mix(1.,.6,here.hills);
    c *= 1.-hollow*(1.-vec3(200.,215.,235.)/255.*.35);
    c = mix(c,c*1.25+vec3(26.,24.,16.)/255.,.26*smoothstep(0.,.030,stand)*(1.-rock*.5));
    // Paint over the downhill strokes on the steep faces only. The foot can
    // cross the hex edge, but the mountain's side keeps its own stone.
    let dry = b.x+b.z;
    if steep > .52 && dry > .08 && (info.z&3u) != PEAKS && here.hills > .12 {
        let hill = smoothstep(.12,.56,here.hills)*(1.-smoothstep(.06,.38,here.peaks));
        if hill > 0. {
            let cover = hill*smoothstep(.08,.65,dry);
            c = hill_face(c,p,lie.xyz,steep,b.z/dry,scale,cover,facing);
        }
    }
    // The board's light leaves open ground a little darker than the light these colours were mixed in.
    return vec4(c*mix(1.1,1.,rock),farm.sways);
}

// The ground of a natural wonder has a paint of its own. It gives way to the land round it on a ragged line, before its
// heights do at the hex's edge (`share` in wonders.rs).
// A reef's and a bay's cover the sea by their own share, wherever there is sea.
fn wonder_paint(at: vec2f, wonder: u32, scale: f32) -> vec4f {
    let level = max(log2(512./(72.*scale)),0.);
    let own = textureSampleLevel(wonders,clamped,at/72.+.5,wonder-1u,level);
    let out = max(abs(at.x),.5*abs(at.x)+.8660254*abs(at.y))/31.176915;
    let ragged = .16*max(grain(at,.1,scale),0.);
    return vec4(own.rgb,own.a*(1.-smoothstep(.8,.99,out+ragged)));
}
fn wondered(ground: vec3f, at: vec2f, wonder: u32, scale: f32) -> vec3f {
    let own = wonder_paint(at,wonder,scale);
    return mix(ground,own.rgb,own.a);
}

// How much of the land round a place is in sight, from 0 where it is all remembered. What is in sight goes over into the rest
// across part of a hex on an uneven line, so that no hex stands out by its sides. The middle of a hex is always its own.
// Then how much of what lies close by is unknown.
fn in_sight(p: vec2f) -> vec2f {
    let row = i32(round(p.y/DOWN));
    var seen = 0.;
    var known = 0.;
    var all = 0.;
    for (var r = row-1; r <= row+1; r++) {
        let col = i32(round(p.x/ACROSS-.5*f32(r&1)));
        for (var c = col-1; c <= col+1; c++) {
            let off = p-middle(vec2(c,r));
            // As far as `SIGHT_REACH` in board.rs.
            let near_by = max(1.-dot(off,off)/3844.,0.);
            let share = near_by*near_by*near_by;
            let hex = hex_at(vec2(c,r)).x&3u;
            all += share;
            known += select(share,0.,hex == 0u);
            seen += select(0.,share,hex == 2u);
        }
    }
    let part = seen/max(known,.0001);
    let drift = raw_swell(p*.024+17.).x+.6*raw_swell(p*.061+4.).x+.35*raw_swell(p*.15).x;
    return vec2(smoothstep(.2,.8,part+drift*part*(1.-part)),1.-known/all);
}

// A colour as it shows with so much of the land round it in sight (`in_sight`), `sea` how much of it is water.
fn remembered(known: vec3f, p: vec2f, sight: vec2f, sea: f32, scale: f32) -> vec3f {
    let past = washed(known);
    // The strokes stand at their full strength as soon as the wash is half in, so that it reads at once. They are stronger where
    // they are hard to see: on pale sand and snow, and on the sea beside the fog.
    let pale = smoothstep(.72,.84,dot(sqrt(past),vec3(.3,.59,.11)));
    let stroke = .26+.12*max(pale,sea*smoothstep(0.,.12,sight.y));
    return mix(past,known,sight.x)*(1.-stroke*hatched(p,scale)*smoothstep(.15,.5,1.-sight.x));
}

// The board's paint at one place, as the square root of its colour, then how much of it is water. `sways` is how much of a gust it
// shows (crops.wgsl).
struct Painted { paint: vec4f, sways: f32 }
fn painted(p: vec2f, scale: f32) -> Painted {
    let pixel = 1./scale;
    let n = near(p);
    let hex = max(n.at,vec2(0));
    let here = shore_at(p);
    // A chipped ice shelf changes only the painted waterline, within
    // the wet margin. The shore read by boats and works stays put.
    var frost = 0.;
    if here.inland > -15.9 && here.inland < 15.75 && wonder_of(n.hex) == 0u {
        frost = frozen_bank(p);
    }
    var chip = 0.;
    if abs(here.inland) < 3. {
        chip = frost*(1.-smoothstep(0.,.25,here.half_width))*(1.-smoothstep(1.5,3.,abs(here.inland)))*(1.8*grain(p,.16,scale)+grain(p,.5,scale));
    }
    let wet = clamp(.7-(here.inland+chip)/4.2,0.,1.);
    let wonder = wonder_of(n.hex);
    var lie = lay_at(p,scale);
    // The board counts a natural wonder as bare rock, for the borders (`natural` in land.rs). Where its paint thins out there is
    // open ground under it.
    if wonder != 0u { lie.w = 0.; }
    let bare = smoothstep(.06,.2,lie.w);
    let sea = smoothstep(.62,.9,wet)*(1.-bare);
    // Open sea covers its bed whole, so nothing is painted on that.
    var dry = vec4f(0.);
    if sea < 1. { dry = land(p,hex,n.hex,lie,here.inland,scale); }
    var base = pow(dry.rgb,vec3(2.2));
    var held = 0.;
    if wonder != 0u && wonder != BAY && wonder != REEF && wonder != BUILT {
        let own = wonder_paint(p-middle(hex),wonder,scale);
        base = mix(base,own.rgb,own.a);
        held = own.a;
    }
    let trodden = worn(base,p,p-middle(hex),n.hex,scale);
    base = trodden.rgb;
    let town_here = (n.hex.w&TOWN) != 0u && n.hex.w>>8u != 0u;
    var paving = select(0.,trodden.a,town_here);
    if (n.hex.x&BURNT) != 0u { base = burnt(base,p,p-middle(hex),n.hex,scale); }
    // A large town in a hex beside this one goes on into it.
    var gates = from_walls(p-middle(hex),n.hex);
    // It may reach further than from one row to the next.
    let row = i32(round(p.y/DOWN));
    for (var k = 0; k < 6; k++) {
        let r = row-1+(k>>1u);
        let beside = vec2(i32(floor(p.x/ACROSS-.5*f32(r&1)))+(k&1),r);
        let town = hex_at(beside);
        let yard = town.w>>8u;
        if (town.w&TOWN) == 0u || yard == 0u || all(beside == n.at) || any(abs(p-middle(beside)) > vec2(.5*ROUND)) { continue; }
        let settled_ = settled(base,p,p-middle(beside),town,scale);
        base = settled_.rgb;
        paving = max(paving,settled_.a);
        gates = min(gates,from_walls(p-middle(beside),town));
    }
    let sight = in_sight(p);
    var road = roaded(base,p,p-middle(hex),n.hex,wonder,scale,gates,1.-sight.x);
    base = mix(road.rgb,base,paving);
    if town_here && (n.hex.x&COBBLES) == 0u { road.a *= 1.-trodden.a; }
    var river = River(base,vec3(0.),1e3,0.);
    if here.half_width > 0. {
        // It ends where it meets the sea.
        // Nor does sand or grass lie on a mountain's wall of stone that it cuts.
        let wall = f32((n.hex.z&3u) == PEAKS)*bare*smoothstep(.7,1.3,length(lie.xy)/max(lie.z,.05))*smoothstep(7.5,11.,height_at(p));
        river = rivered(base,p,here,road.a,(1.-smoothstep(.5,.9,wet))*(1.-wall),scale);
        base = river.color;
    }
    var water = sea;
    // A wonder's own ground is no beach.
    if sea < 1. {
        base = beached(base,p,here,(1.-river.wet)*(1.-bare)*(1.-held)*(1.-road.a),frost,scale);
    }
    if sea > 0. {
        // A river runs on past the shore and spreads out thin.
        let out = max(-here.inland,0.);
        let mouth = (1.-smoothstep(-.3-1.6*out,.3+.4*out,river.far))*(1.-smoothstep(.5,8.,out));
        base = mix(base,mix(sea_at(p,here,frost,scale),pow(river.water,vec3(2.2)),mouth),sea);
        if wonder == REEF || wonder == BAY || wonder == CAUSEWAY {
            base = mix(base,wondered(base,p-middle(hex),wonder,scale),sea);
            // An isle or a headland in it is no water.
            water *= 1.-smoothstep(.85,1.,textureSampleLevel(wonders,clamped,(p-middle(hex))/72.+.5,wonder-1u,0.).a);
        }
    }
    // Round a rock in the surf the water is dark, then breaks white at its foot.
    if sea > 0. && bare < 1. && here.inland > -9. && wonder == 0u && scale > 1. {
        let by = textureSampleLevel(lay,clamped,(p+MARGIN)/vec2f(textureDimensions(lay)),1.6).w;
        let foam = smoothstep(.02,.1,by)*(1.-smoothstep(.25,.4,by))*smoothstep(-.16,.08,grain(p,.7,scale)+.5*grain(p,1.7,scale));
        base = mix(base*(1.-.4*sea*smoothstep(.12,.3,by)),vec3(.8,.88,.86),.8*foam*sea*(1.-bare));
    }
    // A rock in the surf is wet and dark at its foot.
    if bare > 0. && wet > .35 && wonder == 0u {
        base *= 1.-.5*bare*smoothstep(.35,.7,wet)*(1.-smoothstep(-1.2,.35,height_at(p)));
    }
    // The line round each hex: just enough to count hexes by. Plain water shows it more than land does, so it is fainter there.
    base *= 1.-mix(.15,0.,sea)*(1.-river.wet)*(1.-smoothstep(.16,.42+.5*pixel,n.apart))*min(1.,.5*scale);
    let known = max(base,vec3(.0005));
    let land = remembered(known,p,sight,sea,scale);
    // Mark the sand that the wash can reach, including its dry part.
    let wash = .02*step(here.inland,3.6)*step(held,.5)*step(bare,.01);
    let paint = vec4(sqrt(land),max(max(water,river.wet),wash));
    return Painted(paint,dry.a*clear_of(p,n,select(trodden.a,1.,town_here),here,scale));
}

// ---- painted once: a page, its place on the sheet, its left and top on the map, its width there, its texels to a unit
struct Sheet { @builtin(position) clip: vec4f, @location(0) @interpolate(flat) part: vec4f }
@vertex fn page(@builtin(vertex_index) i: u32, @location(0) to: vec4f, @location(1) part: vec4f) -> Sheet {
    let c = vec2(f32(i&1u),f32(i>>1u));
    return Sheet(vec4(to.xy+c*to.zw,0.,1.),part);
}
// Past the known land a page repeats the paint of its edge, so whatever lies under the unknown never reaches it.
fn page_paint(v: Sheet) -> Painted {
    // Counted in whole texels from the page's own corner. Blended from corner to corner it would be rounded otherwise in every
    // place on the sheet, and one page would have as many paints as places.
    let across = round(v.part.z*v.part.w);
    let p = v.part.xy+v.clip.xy%across*(v.part.z/across);
    let n = near(p);
    if n.hex.x == 0u { return Painted(vec4(.45,.47,.35,0.),0.); }
    let at = p-middle(n.at);
    var out = vec2(0.);
    for (var i = 0; i < 6; i++) {
        let d = vec2(cos(f32(i)*1.0471976),sin(f32(i)*1.0471976));
        out += d*max(dot(at-out,d)-31.8,0.);
    }
    return painted(p-out,v.part.w);
}
@fragment fn paint_page(v: Sheet) -> @location(0) vec4f { return page_paint(v).paint; }

// ---- in every frame
// The hex's middle goes along flat, and has to: with none but blended values, a busy graphics chip gives the pixels on the
// edges of triangles slightly other values from some hex onward, so one and the same board makes two pictures.
struct Ground {
    @builtin(position) clip: vec4f,
    @location(0) at: vec3f,
    @location(1) @interpolate(flat) hex: vec2f,
    @location(2) @interpolate(flat) cell: vec2i,
    @location(3) @interpolate(flat) info: vec4u,
}
@vertex fn ground(@location(0) at: vec2f, @location(1) hex: vec2f) -> Ground {
    let z = rim_height(at,hex);
    let row = i32(round(hex.y/DOWN));
    let col = i32(round(hex.x/ACROSS-.5*f32(row&1)));
    let cell = vec2(col,row);
    return Ground(board.view*vec4(at+hex,z,1.),vec3(at,z),hex,cell,hex_at(cell));
}
@vertex fn ground_sun(@location(0) at: vec2f, @location(1) hex: vec2f) -> @builtin(position) vec4f {
    return board.sun_view*vec4(at+hex,rim_height(at,hex),1.);
}
// A line of the page's that this ground hides from the eye, such as a border behind a ridge: it shows through, fainter.
// What lies hidden is wherever the line of sight comes out of the ground or goes into it again. Ground seen nearly edge
// on would leave a thread of the line, so there it counts too, less and less, where it runs just below the ground.
fn hidden_line(p: vec3f) -> vec4f {
    if board.empire.x >= 1. { return vec4(0.); }
    let down = p.z-3.;
    if board.marks.z == 0. || down < 5. { return vec4(0.); }
    let way = normalize(p-board.eye);
    // Low ground hides little: from a Hill the search is two or three steps long.
    let long = min(down/max(-way.z,.05),110.);
    // Most ground has no line behind it, and a look at each block along the way tells, and where to search.
    let blocks = vec2f(textureDimensions(lines));
    let begin = (p.xy-board.marks.xy)/board.marks.zw*blocks;
    let along = way.xy*(long+4.)/board.marks.zw*blocks;
    let looks = ceil(max(abs(along.x),abs(along.y)));
    var first = looks;
    var last = -1.;
    for (var i = 0.; i < looks; i += 1.) {
        if textureLoad(lines,vec2i(clamp(begin+along*(i+.5)/looks,vec2(0.),blocks-1.)),0).x > 0. {
            first = min(first,i);
            last = i;
        }
    }
    if last < 0. { return vec4(0.); }
    let step_ = way*max(4.,long/20.);
    let steps = min(i32(ceil(long/4.)),20);
    let a_look = (long+4.)/looks/length(step_);
    let start = max(i32(first*a_look)-1,0);
    let end = min(i32(ceil((last+1.)*a_look))+1,steps);
    var at = p+step_*f32(start);
    var over = select(at.z-height_at(at.xy),-.01,start == 0);
    var line = vec4f(0.);
    for (var i = start; i < end; i++) {
        at += step_;
        let next = at.z-height_at(at.xy);
        var q = at.xy;
        var share = smoothstep(-2.4,-.6,next)*(1.-smoothstep(.3,.5,abs(next-over)/length(step_)));
        if (next > 0.) != (over > 0.) {
            q -= step_.xy*next/(next-over);
            share = 1.;
        } else if next > 0. {
            share = 0.;
        }
        over = next;
        if share <= 0. { continue; }
        let uv = (q-board.marks.xy)/board.marks.zw;
        if any(uv < vec2(0.)) || any(uv > vec2(1.)) { break; }
        let m = textureSampleLevel(marks,clamped,uv,0.);
        let here = .35*share*smoothstep(.5,.85,m.a)*m;
        if here.a > line.a { line = here; }
    }
    return line;
}
// How the lie of soft land takes the light. People read a shape as lit from above. The sun stands still over the board, so in
// some turned views it shines from below on the screen, and a hill's bright near side and dark far side would look like a pit. There
// its slopes lean the other way in the light, half as far, so the near side is the shaded one. The pale top and
// dark foot tell the shape. Rock keeps its light. The last part lifts a slope out of the hill's own shadow, which would
// draw a black rim along its far side.
fn eased(n: vec3f, rock: f32) -> vec4f {
    let up = normalize(vec2(board.view[0][1],board.view[1][1]));
    let below = smoothstep(.5,.85,-dot(up,normalize(board.sun.xy)))*(1.-smoothstep(.05,.3,rock));
    return vec4(normalize(vec3(n.xy*(1.-1.5*below),n.z)),below*min(6.,12.*length(n.xy)));
}
@fragment fn ground_color(v: Ground) -> @location(0) vec4f {
    let p = v.at.xy+v.hex;
    // Fast exact path: inside the hex Voronoi cell, v.cell is guaranteed to be the nearest hex.
    // Only MSAA pixel centers that fall across the hex edge into a neighbor need near(p).
    let edge_d = max(abs(v.at.x),max(abs(dot(v.at.xy,vec2(.5,.8660254))),abs(dot(v.at.xy,vec2(.5,-.8660254)))));
    var own = Near(v.info,v.cell,v.info,0.);
    if edge_d >= 31.17 { own = near(p); }
    var mark = marks_at(p);
    let lie = textureSample(lay,clamped,(p+MARGIN)/vec2f(textureDimensions(lay)));
    let dx = dpdx(p);
    let dy = dpdy(p);
    let kept = kept_at(p,dx,dy);
    let c = paint_of(kept,dx,dy);
    let a = length(dx);
    let b = length(dy);
    let zoom = 1./max(max(a,b),.001);
    if board.empire.z >= 1. { return on_paper(p,own,c,mark,lie,zoom,fog(vec3(p,v.at.z))); }
    let plain = mark;
    // Bare rock keeps its own colours: of the page's marks it takes lines, not the tint of a whole country, which
    // gives way just as the stone is painted.
    // Mount Fuji's meadow runs on up its slope with no line of rock, so there the tint fades by height, from
    // just over level ground (`OPEN` in land.rs) to a little way up the cone.
    if mark.a > 0. {
        let rise = select(0.,smoothstep(5.,13.,v.at.z),wonder_of(own.hex) == FUJI);
        mark *= 1.-max(stony(p,lie.w,zoom),rise)*(1.-smoothstep(.5,.85,mark.a));
    }
    let at = p-middle(own.at);
    var near_ = 0.;
    if board.near.x > NEAR.x && (own.hex.w&TOWN) != 0u && own.hex.w>>8u != 0u && (own.hex.x&BURNT) == 0u {
        near_ = smoothstep(NEAR.x,NEAR.y,nearness(vec3(p,v.at.z)));
    }
    // Where no road runs, one is far away.
    var road = Course(1e3,0.,1.,1.);
    if (own.hex.w&63u) != 0u && (mark.a > 0. || near_ > 0.) {
        road = course(at,own.hex,wonder_of(own.hex),0.,1./zoom,from_walls(at,own.hex));
    }
    // A road keeps most of its own pale earth under a country's tint, or it takes on a colour no road has. It stays whole under the
    // stripes on occupied land too (`drawOccupied` in render.ts). The border's line, which is opaque, still crosses it.
    if mark.a > 0. && (own.hex.w&63u) != 0u {
        let bed = road.on*(1.-smoothstep(road.half_,road.half_+1.5,road.way));
        mark *= 1.-.75*bed*(1.-smoothstep(.88,.96,mark.a));
    }
    // So does the trodden ground of a town from close by, or it looks like grass again.
    var paint = c.rgb;
    if near_ > 0. {
        paint = lived_in(c,p,at,own.hex,road,edge_d,zoom,near_);
        let far = textureSampleLevel(yards,clamped,at/ROUND+.5,YARDS+(own.hex.w>>8u)-1u,0.).x*18.214-2.;
        let bare = near_*(1.-smoothstep(-.6,4.4,far))*(1.-smoothstep(25.,30.5,edge_d));
        mark *= 1.-.7*bare*(1.-smoothstep(.5,.85,mark.a));
    }
    mark += hidden_line(vec3(p,v.at.z))*(1.-mark.a);
    // Fine unevenness of the paint itself.
    let e = raw_swell(p*.31);
    let g = raw_swell(p*.83);
    let slope_ = normalize(lie.xyz*2.-1.);
    // The ledges of a Hill take the light as the rest of it does. Coming from its sides, so that no stone that runs on into the
    // next hex changes there.
    let ledges = f32((v.info.z&3u) == HILLS)*smoothstep(0.,8.,31.17-edge_d);
    let ease = eased(slope_,lie.w*(1.-ledges));
    var n = normalize(ease.xyz*vec3(vec2(1.-.8*board.empire.x),1.)+(vec3(e.z,e.y,0.)*.16+vec3(g.z,g.y,0.)*.10)*min(1.,.35*zoom));
    var base = paint+in_the_wind(p,kept,dx,dy,own.hex,zoom)*dot(paint,vec3(.3,.6,.1));
    var gloss = c.a;
    if c.a > .004 {
        // Water moves only where it is in sight.
        let seen = f32((own.hex.x&3u) == 2u);
        let live = board.seconds*seen;
        let large = grain(p,.065,zoom);
        let mid = grain(p.yx+vec2(13.,9.),.26,zoom);
        let swell = swell_at(vec2(dot(p,vec2(.128,.034)),dot(p,vec2(-.095,.357)))+vec2(.04,.26)*live+vec2(large,mid)*.43,zoom*2.65);
        let ripple = swell_at(vec2(dot(p,vec2(.255,-.046)),dot(p,vec2(.196,1.08)))+vec2(-.07,.40)*live+swell.x*vec2(.38,.89)+vec2(mid,large)*.66,zoom*.86);
        let w = vec2(.4*p.x+.12*p.y,p.y-.16*p.x)+9.*vec2(mid,large);
        let drift = grain(w+vec2(.9,.5)*live,.021,zoom)-grain(w,.021,zoom);
        let slope = .66*swell.y+.49*ripple.y;
        base *= 1.+c.a*(.21*drift+.06*swell.x+.035*ripple.x+.002*slope);
        n = normalize(mix(n,vec3(.1*vec2(.174*slope-.056*ripple.y,.272*slope+.046*ripple.y),1.),c.a));
        let here = shore_at(p);
        // Clear of the sea a river slides by. Nearer to it the bearing gives way to the depth of the water.
        if here.half_width > 0. && here.inland > 5. {
            let run = run_at(p);
            let flow = stream(p,run,live,zoom)*c.a*smoothstep(5.,7.,here.inland)*dot(run,run);
            // It breaks up where the river turns, and slides by nearly smooth elsewhere. Where one of the two places tells no
            // way, as at a mouth, it does not turn.
            let on = run_at(p+3.5*run);
            let back = run_at(p-3.5*run);
            let turn = smoothstep(.03,.3,1.-dot(on,back))*dot(on,on)*dot(back,back);
            base *= 1.+mix(.45,.9,turn)*flow;
            base = mix(base,vec3(.80,.88,.86),mix(.04,.32,turn)*smoothstep(.08,.24,flow));
        }
        // No surf where a river runs out.
        let mouth = select(1.,smoothstep(1.,5.,from_river(here,half_river(here))),here.half_width > 0.);
        if here.inland < 3.6 && here.inland > -15.9 && mouth > 0. {
            let bank = bank_at(p);
            // Sand gets full swash; icy bays keep offshore breakers on open water without washing over the ice.
            let open = mouth*max(smoothstep(0.,.06,bank.sand)*(1.-bank.ice),.52*bank.ice*smoothstep(.35,.95,c.a))*(1.-smoothstep(0.,.25,bank.crag));
            if open > 0. {
                var surf = surf_at(p,here,live,zoom);
                // It goes round a wonder's isles.
                if wonder_of(own.hex) != 0u { surf.x *= 1.-(1.-c.a)*smoothstep(.8,1.6,-here.inland); }
                let film = surf.y*(1.-c.a)*open*(1.-bank.ice);
                base = mix(base,base*.8+vec3(.10,.16,.15),.6*film);
                base *= 1.+.045*surf.z*open;
                let foam = mix(vec3(.80,.79,.74),vec3(.93,.96,.94),seen);
                base = mix(base,foam,surf.x*open*mix(.4,.88,seen));
                gloss = max(c.a,.8*film)*(1.-.7*surf.x*open);
            }
        }
    }
    // The sunny side of a sand hill is painted pale, for warm light. Where the view puts it in the shade it takes on the brown of
    // the hill's other side, or it looks like grey rock.
    let sand = smoothstep(.01,.06,base.r-base.g)*smoothstep(.0,.25,dot(slope_.xy,normalize(board.sun.xy)));
    base *= mix(vec3(1.),vec3(1.06,.985,.89),sand*ease.w/6.);
    var color = lit(base*base,n,vec3(p,v.at.z+ease.w),v.clip.xy,mix(.9,.34,gloss),.03,1.);
    let fogs = fogs_on(p,own);
    let veil = fogs.x;
    var away = vec3f(0.);
    if veil > 0. {
        away = fog(vec3(p,v.at.z));
        color = mix(color,away,veil);
        // A country's border shows through the fog, and its tint fades into it, but no mark waits for land just found.
        mark *= 1.-fogs.y*(1.-smoothstep(.5,.85,mark.a));
    }
    let whole = vec4(mark.rgb+color*(1.-mark.a),1.-veil);
    if board.empire.z <= 0. { return whole; }
    return mix(whole,on_paper(p,own,c,plain,lie,zoom,away),board.empire.z);
}
// The same place on the Empire map: the paper, the relief as a light hillshade, and a pen line along the coast.
fn on_paper(p: vec2f, own: Near, c: vec4f, mark: vec4f, lie: vec4f, zoom: f32, away: vec3f) -> vec4f {
    let n = normalize(lie.xyz*2.-1.);
    var color = paper_at(c,mark);
    color *= 1.+.16*clamp(dot(n.xy,normalize(board.sun.xy)),-.7,.7)*(1.-c.a);
    let here = shore_at(p);
    let wide = 1.4/zoom;
    let coast = 1.-smoothstep(.4*wide,1.2*wide,abs(here.inland));
    color = mix(color,PAPER_PEN,.55*coast*(1.-smoothstep(.5,.85,mark.a)));
    let veil = fog_on(p,own);
    return vec4(mix(color,away,veil),1.-veil);
}

// ---- the fog's own ground: a skirt from the edge of known land down to a floor that runs past the horizon. The skirt keeps
// a low view from looking under the land.
struct Veil { @builtin(position) clip: vec4f, @location(0) p: vec3f }
@vertex fn skirt(@builtin(vertex_index) i: u32, @location(1) edge: vec3f) -> Veil {
    let t = vec2(cos(edge.z),sin(edge.z));
    let at = t*31.176915+vec2(-t.y,t.x)*36.*(f32(i>>1u)/24.-.5);
    let p = vec3(edge.xy+at,select(-14.,rim_height(at,edge.xy),(i&1u) == 1u));
    return Veil(board.view*vec4(p,1.),p);
}
@vertex fn floor_of_fog(@builtin(vertex_index) i: u32) -> Veil {
    let p = vec3(vec2(f32(i32(i&1u)*2-1),f32(i32(i>>1u)*2-1))*40000.+board.eye.xy,-14.);
    return Veil(board.view*vec4(p,1.),p);
}
@fragment fn veil_color(v: Veil) -> @location(0) vec4f { return vec4(fog(v.p),0.); }
