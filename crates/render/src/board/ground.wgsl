// The board's ground, after light.wgsl. Its paint is worked out once into stored pages (`paint_page`) and only read and
// lit in a frame (`ground_color`). The paintings are the painted map's own, laid
// where that map has them. The host sends the shores and rivers.
@group(1) @binding(0) var heights: texture_2d<f32>;
@group(1) @binding(1) var lay: texture_2d<f32>;
// A hex: 0 unknown, 1 remembered or 2 in sight, with `BURNT` where its work was pillaged, `EDGE` beside land the seat does
// not know or the end of the map, and `BARE_SEA` on water where nothing stands. Its painted ground (`NONE` at sea). `WOOD`, `HILLS` or `PEAKS`, and four times its
// field: 1 a farm, 2 a watered farm, 3 grazing. Sixteen times its natural wonder, from 1, and 512 times
// how much of it has yet to come out of the fog (`LATE` in unveil.rs). Its roads, a bit for each edge
// from the east clockwise, with `TOWN` and `WALLED`, and 256 times its yard: which way its land work is turned, from 1, and
// eight times the work's layer in `yards`. For a town, its place among the towns' own layers, from 1.
@group(1) @binding(2) var hexes: texture_2d<u32>;
// Distance inland, distance inside a river's bank, share of shallow sea, half that river's width.
@group(1) @binding(3) var shore: texture_2d<f32>;
@group(1) @binding(4) var clamped: sampler;
@group(1) @binding(5) var grounds: texture_2d_array<f32>;
@group(1) @binding(6) var repeated: sampler;
@group(1) @binding(7) var wonders: texture_2d_array<f32>;
// The ground round each kind of land work, facing north, and under each town: how far off the work or the nearest house
// stands, and how dark the earth is.
@group(1) @binding(8) var yards: texture_2d_array<f32>;
@group(2) @binding(0) var store: texture_2d_array<f32>;
// Where a page lies in the store, one square a page and one block of them a fineness.
@group(2) @binding(1) var ready: texture_2d<u32>;
@group(2) @binding(2) var marks: texture_2d<f32>;
// Which blocks of the marks have a line in them or half a block away.
@group(2) @binding(3) var lines: texture_2d<f32>;

const ACROSS = 62.35383;
const DOWN = 54.;
const MARGIN = 48.;
const LEAD = 64.;
const FINEST = 10.;
const LEVELS = 5;
const NONE = 255u;
const WOOD = 1u;
const HILLS = 2u;
const PEAKS = 3u;
const BURNT = 4u;
const EDGE = 8u;
const BARE_SEA = 16u;
const TOWN = 64u;
const WALLED = 128u;
// How much ground a town's map covers (`works::TOWN`).
const ROUND = 130.;
// The layers of `yards` that are land works' (`works::YARDS`). Then one for each town.
const YARDS = 16u;
// Natural wonders, in the order of their pack. Then every one an empire built (`GROUND` in landmarks.rs).
const BUILT = 15u;
const ULURU = 1u;
const CANYON = 2u;
const FUJI = 4u;
const CAUSEWAY = 5u;
const BAY = 7u;
const REEF = 8u;

// ---- where things are
fn middle(t: vec2i) -> vec2f { return vec2((f32(t.x)+.5*f32(t.y&1))*ACROSS,f32(t.y)*DOWN); }
fn wonder_of(hex: vec4u) -> u32 { return (hex.z>>4u)&31u; }
fn late(hex: vec4u) -> f32 { return f32(hex.z>>9u)/127.; }
fn hex_at(t: vec2i) -> vec4u {
    let on = all(t >= vec2(0)) && all(t < vec2i(textureDimensions(hexes)));
    return select(vec4(0u,NONE,0u,0u),textureLoad(hexes,max(t,vec2(0)),0),on);
}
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
struct Near { hex: vec4u, at: vec2i, second: vec4u, apart: f32 }
// The nearest known hex, the next one, and how far the place lies from the line between them.
fn near(p: vec2f) -> Near {
    let row = i32(floor(p.y/DOWN));
    var out: Near;
    var one = 1e9;
    var two = 1e9;
    for (var r = row; r <= row+1; r++) {
        let col = i32(floor(p.x/ACROSS-.5*f32(r&1)));
        for (var c = col; c <= col+1; c++) {
            let hex = hex_at(vec2(c,r));
            if hex.x == 0u { continue; }
            let d = distance(p,middle(vec2(c,r)));
            if d < one { two = one; out.second = out.hex; one = d; out.hex = hex; out.at = vec2(c,r); }
            else if d < two { two = d; out.second = hex; }
        }
    }
    if two > 1e8 { out.second = out.hex; }
    out.apart = (two*two-one*one)/(2.*ACROSS);
    return out;
}

// ---- noise
fn seeds(q: vec2f) -> vec4f {
    let ij = vec2u(vec2i(floor(q)));
    let a = vec4u(ij.x)+vec4u(0,1,0,1);
    let b = vec4u(ij.y)+vec4u(0,0,1,1);
    var h = a*374761393u+b*668265263u;
    h = (h^(h>>vec4u(13)))*1274126177u;
    return vec4f(h^(h>>vec4u(16)))/4294967296.-.5;
}
// Smooth noise that fades out before it is finer than a texel. `scale` is texels to a map unit.
fn grain(p: vec2f, frequency: f32, scale: f32) -> f32 {
    let q = p*frequency;
    let c = seeds(q);
    let f = fract(q);
    let t = f*f*(3.-2.*f);
    let n = mix(c.xz,c.yw,t.x);
    return mix(n.x,n.y,t.y)*smoothstep(.58,1.85,scale/frequency);
}
// Its height and its two slopes.
fn raw_swell(q: vec2f) -> vec3f {
    let h = seeds(q);
    let f = fract(q);
    let t = f*f*(3.-2.*f);
    let pair = mix(h.xz,h.yw,t.x);
    return vec3(mix(pair.x,pair.y,t.y),(pair.y-pair.x)*(6.*f.y*(1.-f.y)),mix(h.y-h.x,h.w-h.z,t.y)*(6.*f.x*(1.-f.x)));
}
fn swell_at(q: vec2f, pixels: f32) -> vec3f {
    return raw_swell(q)*smoothstep(vec2(.86,1.74),vec2(2.41,4.28),vec2(pixels)).xyy;
}
// ---- the paint
struct Shore { inland: f32, inside: f32, shallow: f32, half_width: f32 }
fn shore_at(p: vec2f) -> Shore {
    let s = 255.*textureSampleLevel(shore,clamped,(p+vec2(31.176915,36.))/(2.*vec2f(textureDimensions(shore))),0.);
    return Shore((s.x-128.)/8.,(s.y-128.)/16.,s.z/255.,s.w/32.);
}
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
        let r = toss(cell,61u);
        if r.z > .42 { continue; }
        let off = (p-(vec2f(cell)+r.xy)*1.5)*vec2(1.,1.25);
        let size = .13+.34*r.w*r.w;
        let cover = 1.-smoothstep(size-soft,size+soft,length(off));
        if cover > out.x { out = vec3(cover,dot(off,board.sun.xy)/size,r.w); }
    }
    return vec3(out.x*smoothstep(3.,7.,scale),out.yz);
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
// `gates` is how far off the nearest Walls run. They may be those of a town in the next hex.
fn course(at: vec2f, hex: vec4u, wonder: u32, rough: f32, pixel: f32, gates: f32) -> Course {
    let bits = hex.w;
    let ways = countOneBits(bits&63u);
    let open = (bits&TOWN) == 0u && wonder == 0u;
    // In a town it frays out on the square, over less ground.
    let ends = select(smoothstep(1.,16.,length(at)+rough),smoothstep(0.,9.,distance(at,square_of(hex))+.7*rough),(bits&TOWN) != 0u);
    let on = select(1.,ends,ways == 1u && wonder == 0u);
    let wide = select(2.55,1.9,(bits&TOWN) != 0u);
    let gate = mix(1.27,wide,smoothstep(2.75,6.05,gates));
    let half_ = max(gate*mix(.45,1.,on),1.3*pixel);
    var way = 0.;
    if wonder == 0u { way = from_road(at,bits,square_of(hex)); } else { way = from_wonder_road(at,bits,wonder); }
    let meets = select(0.,1.-smoothstep(2.,10.,distance(at,square_of(hex))),ways > 2u && open);
    return Course(way,meets,half_,on);
}
// The road over the ground: a pale bed of packed earth between dark banks, so that it can be told from grass, dry
// ground and snow alike. Neither is ever too narrow to see. Near by, wheels have worn two tracks in it with a little
// grass between them, and its banks are ragged. Where ways meet they widen into one trodden place. It draws in to fit
// the gate of a walled town, and where it leads no further the grass takes it back. The last value is how much of the
// ground is road.
fn roaded(ground: vec3f, p: vec2f, at: vec2f, hex: vec4u, wonder: u32, scale: f32, gates: f32) -> vec4f {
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
    let far = way-1.8*meets+.5*grain(p,.23,scale)+.4*grain(p,.9,scale)+.4*grain(p,2.3,scale)+.6*blades;
    let ragged = far+.9*grain(p,.4,scale)+.9*grain(p,1.3,scale);
    let soft = .05+.5*pixel;
    let road = (1.-smoothstep(half_-soft,half_+soft,far))*smoothstep(0.,.45,on+.5*blades*(1.-on));
    let edge = (1.-smoothstep(half_+.45*bank,half_+1.25*bank+.4*pixel,ragged))*on;
    let dusty = (1.-smoothstep(half_+bank,half_+bank+3.2,ragged))*on;
    // The tracks keep to their line, whatever the banks do.
    let near_ = smoothstep(1.6,3.2,scale)*(1.-meets);
    let rut = near_*(1.-smoothstep(.12*half_,.3*half_+.35*pixel,abs(way+.35*grain(p,.3,scale)+.2*grain(p,1.1,scale)-.5*half_)));
    let crown = near_*(1.-smoothstep(.12*half_,.3*half_,way))*smoothstep(-.05,.25,grain(p,.17,scale)+.4*blades);
    var c = mix(vec3(214.,198.,162.),vec3(236.,224.,196.),1.-smoothstep(.3*half_,half_,far+.8*grain(p,.6,scale)))/255.;
    c *= 1.+.12*grain(p,.46,scale)+.14*grain(p,1.6,scale)+.05*blades;
    c = mix(c,vec3(150.,124.,88.)/255.,.62*rut);
    let stone = stones(p,scale);
    c = mix(c,mix(vec3(140.,135.,124.),vec3(196.,190.,176.),stone.z)/255.*(1.+.22*stone.y),.7*stone.x*(1.-rut));
    var beside = mix(ground,ground*vec3(.85,.72,.52),.7*dusty);
    beside = mix(beside,pow(vec3(92.,72.,46.)/255.*(1.+.3*grain(p,1.1,scale)),vec3(2.2)),.8*edge);
    return vec4(mix(beside,mix(pow(c,vec3(2.2)),ground,.4*crown),road),road);
}
// Trodden earth under and round a land work, and a cart track from it to the road in the middle of the hex. Where no road
// waits there, the track is lost in the grass.
// The last value is how much of the ground it covers.
fn worn(ground: vec3f, p: vec2f, at: vec2f, ways: u32, scale: f32) -> vec4f {
    let yard = ways>>8u;
    if yard == 0u { return vec4(ground,0.); }
    if (ways&TOWN) != 0u { return vec4(settled(ground,p,at,yard,scale),1.); }
    let turn = (f32(yard&7u)-1.)*1.0471976;
    let q = vec2(cos(turn)*at.x+sin(turn)*at.y,cos(turn)*at.y-sin(turn)*at.x);
    let own = textureSampleLevel(yards,clamped,q/72.+.5,yard>>3u,0.).xy;
    let grass = brushed_on(p,vec2(.33,.944),vec2(2.7,.5),.9,41u,scale);
    let rough = 1.7*grain(p,.15,scale)+1.1*grain(p,.5,scale)+.8*grass.shade*grass.cover;
    // It wears out before the hex ends, so no yard is cut off straight at the edge.
    let inside = 31.177-max(abs(at.x),.5*abs(at.x)+.8660254*abs(at.y));
    let trodden = (1.-smoothstep(.6,4.6,own.x*18.214-2.+2.*rough))*smoothstep(.3,3.6,inside-.9*rough);
    let side = abs(q.x-2.2*sin(q.y*.21+f32(yard)));
    let lost = select(smoothstep(-15.,-1.,q.y+3.*rough),0.,(ways&63u) != 0u);
    let lane = (1.-smoothstep(1.4,2.9,max(side,max(q.y+1.,-21.-q.y))+.8*rough))*(1.-lost);
    let ruts = lane*(1.-smoothstep(.2,.65,abs(side-1.1)+.25*rough));
    var earth = mix(vec3(196.,184.,156.),vec3(158.,133.,97.),smoothstep(0.,.42,own.y));
    // Dark earth is dark only on grass. On sand, dry plains and snow it takes on the ground's own tone, or it looks burnt.
    let dark = smoothstep(.42,.9,own.y);
    let green = smoothstep(0.,.06,ground.g-ground.r);
    earth = mix(mix(earth,vec3(92.,78.,62.),dark)/255.,sqrt(ground),.5*dark*(1.-green));
    earth *= 1.+.16*grain(p,.46,scale)+.18*grain(p,1.6,scale)+.07*grass.shade*grass.cover;
    let cover = max(trodden,.8*lane);
    return vec4(mix(ground,pow(earth,vec3(2.2)),.86*cover)*(1.-.24*ruts),cover);
}
// The ground of a pillaged land work, burnt round what stood there and through its pen. The land shows through the char. Flames ran
// out from it before the wind in tongues, and past them the grass is only singed. The char is nearly grey: a country's red or yellow
// over a brown one makes it mud.
fn burnt(ground: vec3f, p: vec2f, at: vec2f, ways: u32, scale: f32) -> vec3f {
    let yard = ways>>8u;
    if yard == 0u { return ground; }
    let turn = (f32(yard&7u)-1.)*1.0471976;
    let q = vec2(cos(turn)*at.x+sin(turn)*at.y,cos(turn)*at.y-sin(turn)*at.x);
    // A farm's fields burn with it: `WORN` in works.rs lists the two farms first.
    let field = select(1e3,length(at)-20.,(yard>>3u) < 2u);
    let off = min(textureSampleLevel(yards,clamped,q/72.+.5,yard>>3u,0.).x*18.214-4.,field);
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
// edge of its own: it gives out in tongues, and grass grows through it wherever nobody walks.
fn settled(ground: vec3f, p: vec2f, at: vec2f, yard: u32, scale: f32) -> vec3f {
    let own = textureSampleLevel(yards,clamped,at/ROUND+.5,YARDS+yard-1u,0.).xy;
    let grass = brushed_on(p,vec2(.33,.944),vec2(2.7,.5),.9,41u,scale);
    let rough = 2.6*grain(p,.11,scale)+1.7*grain(p,.4,scale)+.8*grain(p,1.3,scale)+.9*grass.shade*grass.cover;
    let far = own.x*18.214-2.;
    let trodden = 1.-smoothstep(-.6,3.4,far+1.5*rough);
    var earth = mix(vec3(198.,186.,158.),vec3(150.,126.,94.),smoothstep(.2,.68,own.y))/255.;
    earth = mix(earth,vec3(150.,147.,139.)/255.,smoothstep(.86,.95,own.y));
    // It takes on a little of the land it lies on, so that a town in the desert is sandy and one in the snow is pale.
    earth = mix(earth,sqrt(ground),.22);
    let stone = stones(p,scale);
    earth *= 1.+.17*grain(p,.3,scale)+.15*grain(p,1.6,scale)+.07*grass.shade*grass.cover;
    earth = mix(earth,mix(vec3(140.,135.,124.),vec3(196.,190.,176.),stone.z)/255.*(1.+.22*stone.y),.6*stone.x);
    return mix(ground*(1.-.16*trodden*(1.-trodden)*4.),pow(earth,vec3(2.2)),.9*trodden);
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
// The ground by weight: plains, grassland, desert, tundra. Then how much is wood, how much hills and how much mountains.
struct Grounds { biome: vec4f, wood: f32, hills: f32, peaks: f32 }
fn grounds_at(p0: vec2f, scale: f32) -> Grounds {
    // The borders between grounds wander, by 13 units at most, so that the middle of a hex always shows its own.
    let bend = 48.*vec2(grain(p0,.026,scale),grain(p0.yx+vec2(40.,7.),.026,scale))
        +10.*vec2(grain(p0,.09,scale),grain(p0.yx,.1,scale));
    let p = p0+bend*min(1.,13./max(length(bend),.001));
    let row = i32(floor(p.y/DOWN));
    var out: Grounds;
    var all_ = 0.;
    for (var r = row; r <= row+1; r++) {
        let col = i32(floor(p.x/ACROSS-.5*f32(r&1)));
        for (var c = col; c <= col+1; c++) {
            let hex = hex_at(vec2(c,r));
            let ground = hex.y&255u;
            if ground > 3u { continue; }
            let d = distance(p,middle(vec2(c,r)));
            let k = exp(-.0055*d*d)+1e-9;
            out.biome[ground] += k;
            out.wood += k*f32((hex.z&3u) == WOOD);
            out.hills += k*f32((hex.z&3u) == HILLS);
            out.peaks += k*f32((hex.z&3u) == PEAKS);
            all_ += k;
        }
    }
    let w = pow(out.biome/max(all_,1e-9),vec4(1.4));
    // A spit of land in the sea, with no known land near it, is dry plains. Without a ground it would be black.
    out.biome = select(w/max(dot(w,vec4(1.)),1e-9),vec4(1.,0.,0.,0.),all_ == 0.);
    out.wood = smoothstep(.35,.75,out.wood/max(all_,1e-9));
    out.hills /= max(all_,1e-9);
    out.peaks /= max(all_,1e-9);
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
    var out: Stroke;
    var all_ = 1e-6;
    for (var k = 0; k < 27; k++) {
        let cell = home+vec2(k%3-1,(k/3)%3-1);
        let r = toss(cell,salt+u32(k/9));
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
    }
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
const CROPS = array<vec4f,11>(vec4(153.,161.,109.,1.8),vec4(189.,176.,123.,1.224),vec4(149.,130.,98.,2.016),
    vec4(178.,165.,120.,1.224),vec4(139.,151.,102.,1.584),vec4(195.,182.,133.,1.296),vec4(159.,164.,115.,1.8),
    vec4(157.,138.,103.,2.016),vec4(183.,173.,122.,1.224),vec4(145.,156.,105.,1.584),vec4(170.,160.,115.,1.44));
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
    let crop = CROPS[u32(own.x*11.)];
    let mid = (q-off)*OBLONG;
    let watered = plot_watered(vec2(dot(mid,vec2(ASKEW.x,-ASKEW.y)),dot(mid,ASKEW.yx)),own_water);
    let a = own.y*3.1415927;
    let way = vec2(cos(a),sin(a));
    let side = vec2(-way.y,way.x);
    let there = vec2(dot(off*OBLONG,vec2(ASKEW.x,-ASKEW.y)),dot(off*OBLONG,ASKEW.yx));
    let across = dot(there,side)+1.8*sin(.061*dot(there,way)+6.*own.z);
    // Wide rows: they must read from the game's own height.
    let row = 1.35*crop.w;
    let wave = 6.2831853*across/row;
    // Where the rows are too fine to draw without a shimmer, rows twice as wide take over, then none.
    let fine = smoothstep(2.,4.,row*scale);
    let broad = (1.-fine)*smoothstep(2.,4.,2.*row*scale);
    var out: Farm;
    out.way = way;
    var c = crop.rgb/255.*(1.+.17*(fine*cos(wave)+broad*cos(.5*wave))-.20*(fine*sin(wave)+broad*sin(.5*wave))*dot(side,board.sun.xy));
    let green = select(vec3(118.,132.,88.),vec3(96.,128.,84.),watered)/255.;
    if watered { c = mix(c,vec3(128.,156.,96.)/255.,.3); }
    c = mix(green,c,smoothstep(1.,2.1,bank));
    // Watered fields have a ditch down the middle of every bank.
    if watered { c = mix(vec3(96.,138.,142.)/255.,c,smoothstep(.45,1.1+.4/scale,bank)); }
    out.color = c;
    let ragged = min(7.*grain(p,.075,scale)+3.*grain(p,.26,scale),3.);
    let deep = deep_in_farmland(p-middle(hex),hex);
    out.cover = smoothstep(3.5,5.5,deep+ragged);
    out.sways = sways(crop)*smoothstep(1.4,3.2,bank)*out.cover*smoothstep(1.,3.,deep);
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

// The stone of a mountain: warm beds of it, one over another and all tipped the same way, with rubble where it runs out
// into the grass. `desert` is how much of the land round it is.
fn crag(p: vec2f, q: vec2f, lie: vec4f, shade: f32, desert: f32, scale: f32) -> vec3f {
    // Planes that face away from the sun are little darker in paint: the board's light shades them, and twice was black.
    var s = mix(vec3(128.,117.,103.),vec3(120.,109.,96.),smoothstep(.34,.42,shade));
    s = mix(s,vec3(156.,143.,124.),smoothstep(.6,.92,shade));
    s = mix(s,mix(vec3(134.,116.,97.),vec3(164.,145.,120.),smoothstep(.4,.9,shade)),.7*desert);
    // Some beds are pale and some dark, and none is as thick as the next.
    let bed = height_at(p)+.16*dot(p,vec2(.8,-.6))+5.*grain(p,.03,scale)+1.2*grain(p,.21,scale);
    let steep = smoothstep(.5,1.3,length(lie.xy)/max(lie.z,.05));
    let beds = grain(vec2(bed,7.3),.23,3.*scale)+.55*grain(vec2(bed,31.7),.71,scale);
    s *= 1.+mix(.14,.34,steep)*beds;
    s *= mix(vec3(1.),vec3(1.05,1.,.93),clamp(.4+3.*grain(q,.05,scale),0.,1.));
    let rubble = (1.-smoothstep(.2,.46,lie.w))*(1.-.45*steep);
    if rubble <= 0. { return s/255.; }
    let stone = stones(p,scale);
    var scree = mix(vec3(158.,150.,130.),vec3(184.,162.,128.),desert)*(1.+.25*grain(p,.5,scale)+.2*grain(p,1.4,scale));
    scree *= 1.+stone.x*(.16*stone.y+.24*(stone.z-.5));
    return mix(s,scree,.85*rubble)/255.;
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
fn land(p: vec2f, hex: vec2i, info: vec4u, lie: vec4f, scale: f32) -> vec4f {
    let here = grounds_at(p,scale);
    let steep = length(lie.xy)/max(lie.z,.05);
    let rock = stony(p,lie.w,scale);
    // Neighbouring strokes follow each other: one slow bend for the whole country, and straight down any slope.
    let angle = -.75-2.6*(grain(p,.021,scale)+.45*grain(p.yx,.045,scale));
    let dunes = vec2(.40776,.91309);
    var way = mix(double(vec2(cos(angle),sin(angle))),double(dunes),here.biome.z);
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
    let size = mix(vec2(4.6,.85)*b.x+vec2(5.7,1.35)*b.y+vec2(5.8,1.5)*b.z+vec2(5.2,1.25)*b.w,vec2(3.1,.8),max(rock,.6*farm.cover));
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
        let large = grain(q,.021,scale);
        let patch_ = grain(q.yx+vec2(61.,17.),.04,scale);
        let grass = toned(q,1,scale,vec3(.704,.748,.529),vec3(169.,182.,136.),.8)*(1.+.10*large);
        c = g.biome.y*grass+g.biome.x*toned(q,0,scale,vec3(.847,.792,.572),vec3(188.,184.,146.),1.)*(1.+.08*large);
        // Dry earth here, cooler growth there.
        c = mix(c,c*.45+vec3(150.,130.,92.)/255.*.55*(g.biome.x+g.biome.y),.16*smoothstep(.1,.26,patch_));
        c = mix(c,c*vec3(214.,222.,206.)/255.,.35*smoothstep(.06,.24,-patch_));
        c *= mix(vec3(1.),vec3(208.,210.,200.)/255.,.8*g.wood);
        if g.biome.z > 0. {
            // Long low dunes: a pale crest, then the steep side away from the wind. They crowd here and spread there, and
            // between the fields of them the sand lies bare, so that no two hexes have the same.
            let phase = fract(dot(q,vec2(.91309,-.40776))/27.+2.6*grain(q,.012,scale)+1.1*grain(q,.031,scale));
            let field_ = smoothstep(-.14,.12,grain(q.yx+vec2(23.,91.),.0135,scale));
            let sand = toned(q,2,scale,vec3(.909,.829,.636),vec3(208.,191.,152.),1.);
            let lee = smoothstep(.74,.80,phase)*(1.-smoothstep(.90,1.,phase));
            let crest = smoothstep(.50,.74,phase)*step(phase,.74);
            c += g.biome.z*mix(mix(sand,vec3(190.,165.,126.)/255.,.55*lee*field_),vec3(222.,208.,172.)/255.,.45*crest*field_);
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
            c += g.biome.w*mix(mix(frozen,vec3(224.,228.,222.)/255.,some*crest),vec3(146.,160.,168.)/255.,some*lee);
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
        var h = c*mix(vec3(1.),vec3(228.,232.,218.)/255.,b.x+b.y);
        // Each biome's hills stay covered by its own ground, with a warm lit brow and a deeper lee slope.
        h = mix(h,vec3(114.,128.,96.)/255.,.52*shadow_*(b.x+b.y));
        h = mix(h,vec3(186.,192.,154.)/255.,.28*crest*(b.x+b.y));
        h = mix(h,vec3(152.,122.,82.)/255.,.56*shadow_*b.z);
        let brink = smoothstep(.46,.50,lit_)*(1.-smoothstep(.53,.68,lit_))*crown;
        h = mix(h,vec3(232.,217.,182.)/255.,(.30*crest+.45*brink)*b.z);
        h = mix(h,vec3(144.,152.,148.)/255.,.45*shadow_*b.w);
        h = mix(h,vec3(212.,218.,214.)/255.,.30*crest*b.w);
        h = mix(h,vec3(168.,158.,122.)/255.,.18*smoothstep(.45,.75,steep+.6*grain(q,.09,scale))*(1.-b.w));
        c = mix(c,h,rise);
    }
    c *= 1.-.27*foot*vec3(1.,.94,.82);
    if farmland { c = mix(c,farm.color,farm.cover); }
    if field == 3u {
        let grazed = 1.-smoothstep(20.,29.,distance(p,middle(hex))+14.*grain(p,.07,scale));
        c = mix(c,vec3(172.,186.,128.)/255.,.45*grazed);
    }
    let shade = facing+.24*grain(q,.27,scale)+.12*grain(q,.8,scale);
    if rock > 0. {
        let s = crag(p,q,lie,shade,b.z,scale);
        // Only the highest peaks carry snow, but in cold country it lies low, and in a desert there is next to none.
        let line = .79+.18*b.z-.23*b.w;
        let snow = smoothstep(line-.03,line+.04,lie.w+.03*over.shade);
        var w = mix(vec3(178.,179.,182.),vec3(207.,203.,192.),smoothstep(.40,.56,shade));
        w = mix(w,vec3(236.,228.,212.),smoothstep(.60,.80,shade))/255.;
        // Rocks at a river's source on a Hill take the stone of its own ground, and carry no snow. That goes by the hex
        // itself, or the side of a mountain by a Hill turns grey.
        let stone = mat3x3f(vec3(99.,101.,94.),vec3(127.,129.,118.),vec3(151.,153.,139.))*(b.x+b.y)
            +mat3x3f(vec3(120.,96.,72.),vec3(160.,130.,98.),vec3(188.,158.,122.))*b.z
            +mat3x3f(vec3(132.,135.,133.),vec3(158.,161.,158.),vec3(182.,185.,181.))*b.w;
        let low = mix(mix(stone[0],stone[1],smoothstep(.34,.42,shade)),stone[2],smoothstep(.82,.92,shade))/255.;
        c = mix(c,mix(mix(s,w,snow),low,f32((info.z&3u) == HILLS)),rock);
    }
    // Dark strokes under, then own colour and pale ones over them, each with a little of its own.
    let bold = mix(.095*(b.x+b.y)+.03*b.z+.065*b.w,.13,rock)*(1.-.5*farm.cover);
    let deep = smoothstep(.35,.9,abs(over.shade))*sign(over.shade);
    c *= 1.-.09*under.cover*mix(1.,.3,b.z)*bare+.05*under.shade;
    c *= 1.+over.cover*(bold*deep+.02*over.shade+.07*over.light);
    // Hollows go dark and warm, ridges catch the light.
    let stand = standing(p);
    let hollow = .42*smoothstep(0.,.030,-stand)*mix(1.,.6,here.hills);
    c *= 1.-hollow*(1.-vec3(200.,215.,235.)/255.*.35);
    c = mix(c,c*1.25+vec3(26.,24.,16.)/255.,.26*smoothstep(0.,.030,stand)*(1.-rock*.5));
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

// The board's paint at one place, as the square root of its colour, then how much of it is water. `sways` is how much of a gust it
// shows (crops.wgsl).
struct Painted { paint: vec4f, sways: f32 }
fn painted(p: vec2f, scale: f32) -> Painted {
    let pixel = 1./scale;
    let n = near(p);
    let hex = max(n.at,vec2(0));
    let here = shore_at(p);
    let wet = clamp(.7-here.inland/4.2,0.,1.);
    let wonder = wonder_of(n.hex);
    var lie = lay_at(p,scale);
    // The board counts a natural wonder as bare rock, for the borders (`natural` in land.rs). Where its paint thins out there is
    // open ground under it.
    if wonder != 0u { lie.w = 0.; }
    let bare = smoothstep(.06,.2,lie.w);
    let dry = land(p,hex,n.hex,lie,scale);
    var base = pow(dry.rgb,vec3(2.2));
    var held = 0.;
    if wonder != 0u && wonder != BAY && wonder != REEF && wonder != BUILT {
        let own = wonder_paint(p-middle(hex),wonder,scale);
        base = mix(base,own.rgb,own.a);
        held = own.a;
    }
    let trodden = worn(base,p,p-middle(hex),n.hex.w,scale);
    base = trodden.rgb;
    if (n.hex.x&BURNT) != 0u { base = burnt(base,p,p-middle(hex),n.hex.w,scale); }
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
        base = settled(base,p,p-middle(beside),yard,scale);
        gates = min(gates,from_walls(p-middle(beside),town));
    }
    let road = roaded(base,p,p-middle(hex),n.hex,wonder,scale,gates);
    base = road.rgb;
    var river = River(base,vec3(0.),1e3,0.);
    if here.half_width > 0. {
        // It ends where it meets the sea.
        river = rivered(base,p,here,road.a,1.-smoothstep(.5,.9,wet),scale);
        base = river.color;
    }
    let sea = smoothstep(.62,.9,wet)*(1.-bare);
    var water = sea;
    // A wonder's own ground is no beach.
    if sea < 1. { base = beached(base,p,here,(1.-river.wet)*(1.-bare)*(1.-held),scale); }
    if sea > 0. {
        // A river runs on past the shore and spreads out thin.
        let out = max(-here.inland,0.);
        let mouth = (1.-smoothstep(-.3-1.6*out,.3+.4*out,river.far))*(1.-smoothstep(.5,8.,out));
        base = mix(base,mix(sea_at(p,here,scale),pow(river.water,vec3(2.2)),mouth),sea);
        if wonder == REEF || wonder == BAY || wonder == CAUSEWAY {
            base = mix(base,wondered(base,p-middle(hex),wonder,scale),sea);
            // An isle or a headland in it is no water.
            water *= 1.-smoothstep(.85,1.,textureSampleLevel(wonders,clamped,(p-middle(hex))/72.+.5,wonder-1u,0.).a);
        }
    }
    // The line round each hex. Plain water shows it more than land does, so it is fainter there.
    base *= 1.-mix(.21,.10,sea)*(1.-river.wet)*(1.-smoothstep(.16,.42+.5*pixel,n.apart))*min(1.,.5*scale);
    // Fog changes within a texel, from the nearest hex to the next.
    let known = max(base,vec3(.0005));
    let past = washed(known)*(1.-.24*hatched(p,scale));
    let side = clamp(.5+n.apart*scale,0.,1.);
    let live = mix(f32((n.second.x&3u) == 2u),f32((n.hex.x&3u) == 2u),side);
    // The sand the waves reach is marked as barely wet, so that a frame knows to look for them there. None reach a wonder's
    // own ground.
    let paint = vec4(sqrt(mix(past,known,live)),max(max(water,river.wet),.02*step(here.inland,3.6)*step(held,.5)));
    return Painted(paint,dry.a*clear_of(p,n,trodden.a,here,scale));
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

// ---- fog of war
// It lies over all the player does not know. Its colour comes from the line of sight alone, as if painted on two flat
// sheets, so it is one unbroken fog over whatever land, skirt or floor it hides, and tells nothing of them.
fn cloud(at: vec2f, pixels: f32) -> f32 {
    let bent = at+90.*vec2(raw_swell(at*.0061).x,raw_swell(at.yx*.0057+31.).x);
    var p = bent;
    var sum = 0.;
    var share = 1.;
    var each = .0052;
    for (var i = 0; i < 5; i++) {
        sum += share*raw_swell(p*each).x*smoothstep(.7,2.5,pixels/each);
        p = vec2(.8*p.x-.6*p.y,.6*p.x+.8*p.y)+vec2(71.,-43.);
        each *= 2.07;
        share *= .5;
    }
    return sum;
}
fn fog(p: vec3f) -> vec3f {
    let ray = p-board.eye;
    let far = length(ray);
    let down = max(-ray.z/far,.02);
    // The low sheet lies on the land and the high one drifts across it as the view turns.
    let away = vec2(board.eye.z,max(board.eye.z-34.,1.))/down;
    let pixels = board.reach.w*down/away;
    let low = cloud(board.eye.xy+ray.xy/far*away.x,pixels.x);
    let high = cloud((board.eye.xy+ray.xy/far*away.y)*.8+vec2(517.,263.),pixels.y/.8);
    // From far off it is calmer, so that the land stands out.
    let light = clamp(.5+(.62*low+.42*high)*mix(.5,1.,smoothstep(.3,1.2,pixels.x)),0.,1.);
    return mix(vec3(.745,.700,.605),vec3(.950,.925,.855),light);
}
// How deep the fog lies at a place, by how much of what lies round it is unknown: the hexes with their middles near by, the
// nearer the more. That share is a third where three hexes meet round a corner of known land and more along its sides, so
// all the fog lies there and past them. Further in its lines run smooth, and do not follow the hexes. On land it stops
// short, to leave clear what stands there and what the page marks. Bare sea has little to hide, and shows every bay in
// the line: there it looks further round, and lies deeper and smoother.
fn fog_on(p: vec2f, n: Near) -> f32 { return fogs_on(p,n).x; }
// The same now, while land just found still comes out of it, and then how deep it rests once that is done.
fn fogs_on(p: vec2f, n: Near) -> vec2f {
    if n.hex.x == 0u { return vec2(1.); }
    if (n.hex.x&EDGE) == 0u { return vec2(0.); }
    let row = i32(round(p.y/DOWN));
    // On land, then on bare sea.
    var hidden = vec2f(0.);
    var unknown = vec2f(0.);
    var all = vec2f(0.);
    // Now, then at rest.
    var water = vec2f(0.);
    for (var r = row-1; r <= row+1; r++) {
        let col = i32(round(p.x/ACROSS-.5*f32(r&1)));
        for (var c = col-1; c <= col+1; c++) {
            let off = p-middle(vec2(c,r));
            let near_by = max(1.-dot(off,off)/vec2(3136.,4900.),vec2(0.));
            let share = near_by*near_by*near_by;
            let hex = hex_at(vec2(c,r));
            all += share;
            // Land just found is still partly unknown.
            let dark = select(late(hex),1.,hex.x == 0u);
            hidden += dark*share;
            if hex.x == 0u { unknown += share; }
            if (hex.x&BARE_SEA) != 0u { water += vec2(1.-dark,1.)*share.y; }
        }
    }
    let ragged = clamp(.5+2.*raw_swell(p*.027).x+1.3*raw_swell(p*.075+9.).x,0.,1.);
    let thin = mix(vec2(.1,.13),vec2(.05,.035),ragged);
    let full = mix(vec2(.325),vec2(.26,.15),ragged);
    let now = smoothstep(thin,full,hidden/all);
    let rest = smoothstep(thin,full,unknown/all);
    // On the first frame of a find nothing round a place may be clear yet.
    let sea = smoothstep(vec2(.3),vec2(.8),water/max(all.y-vec2(hidden.y,unknown.y),vec2(.0001)));
    return mix(vec2(now.x,rest.x),vec2(now.y,rest.y),sea);
}
// The same on the plain plot of a wonder on unknown land, `at` from its middle. It ends in fog all round.
fn fog_on_plot(at: vec3f, p: vec2f) -> f32 {
    let far = max(abs(at.x),max(abs(dot(at.xy,vec2(.5,.8660254))),abs(dot(at.xy,vec2(.5,-.8660254)))));
    let deep = 31.176915-far;
    // What is built on it stands out of the fog.
    return (1.-smoothstep(0.,13.+12.*raw_swell(p*.055).x,deep))*(1.-smoothstep(.3,2.,at.z));
}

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
// The page's own marks over the lit ground, in the page's own colours.
fn marks_at(p: vec2f) -> vec4f {
    if board.marks.z == 0. { return vec4(0.); }
    let uv = (p-board.marks.xy)/board.marks.zw;
    let m = textureSample(marks,clamped,uv);
    return select(m,vec4(0.),any(uv < vec2(0.)) || any(uv > vec2(1.)));
}
// Same for non-uniform callers (marks has a single mip level).
fn marks_at_level(p: vec2f) -> vec4f {
    if board.marks.z == 0. { return vec4(0.); }
    let uv = (p-board.marks.xy)/board.marks.zw;
    if any(uv < vec2(0.)) || any(uv > vec2(1.)) { return vec4(0.); }
    return textureSampleLevel(marks,clamped,uv,0.);
}
// A line of the page's that this ground hides from the eye, such as a border behind a ridge: it shows through, fainter.
// What lies hidden is wherever the line of sight comes out of the ground or goes into it again. Ground seen nearly edge
// on would leave a thread of the line, so there it counts too, less and less, where it runs just below the ground.
fn hidden_line(p: vec3f) -> vec4f {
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
        let here = .7*share*smoothstep(.5,.85,m.a)*m;
        if here.a > line.a { line = here; }
    }
    return line;
}
// Where the stored paint of a place lies: at the right fineness, or the next that is painted here. `scale` is its
// texels to a unit, or 0 where nothing is painted.
struct Kept { at: vec2f, layer: u32, scale: f32 }
fn kept_at(p: vec2f, dx: vec2f, dy: vec2f) -> Kept {
    let a = length(dx);
    let b = length(dy);
    let foot = max(min(a,b),max(a,b)/8.);
    let size = vec2i(textureDimensions(ready))/vec2(1,LEVELS);
    var place = vec4u(0u);
    var at = vec2f(0.);
    var scale = FINEST;
    for (var level = clamp(i32(floor(log2(FINEST*foot)+.02)),0,LEVELS-1); level < LEVELS; level++) {
        scale = FINEST/f32(1u<<u32(level));
        let q = vec2i(floor((p+LEAD)*scale/240.));
        place = textureLoad(ready,clamp(q,vec2(0),size-1)+vec2(0,level*size.y),0);
        // In 256ths of a texel, as fine as the chip blends: with more, the same place would be rounded otherwise in every page of
        // the store.
        if place.w == 1u { at = vec2f(place.xy)*256.+8.+round(256.*((p+LEAD)*scale-vec2f(q)*240.))/256.; break; }
    }
    return Kept(at,place.z,scale*f32(place.w));
}
// The stored paint at a place, as `painted` gives it.
fn stored(p: vec2f, dx: vec2f, dy: vec2f) -> vec4f { return paint_of(kept_at(p,dx,dy),dx,dy); }
fn paint_of(kept: Kept, dx: vec2f, dy: vec2f) -> vec4f {
    if kept.scale == 0. { return vec4(.45,.47,.35,0.); }
    let whole = vec2f(textureDimensions(store).xy);
    return textureSampleGrad(store,repeated,kept.at/whole,kept.layer,dx*kept.scale/whole,dy*kept.scale/whole);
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
    // Bare rock keeps its own colours: of the page's marks it takes lines, not the tint of a whole country, which
    // gives way just as the stone is painted.
    // Mount Fuji's meadow runs on up its slope with no line of rock, so there the tint fades by height, from
    // just over level ground (`OPEN` in land.rs) to a little way up the cone.
    if mark.a > 0. {
        let rise = select(0.,smoothstep(5.,13.,v.at.z),wonder_of(own.hex) == FUJI);
        mark *= 1.-max(stony(p,lie.w,zoom),rise)*(1.-smoothstep(.5,.85,mark.a));
    }
    // A road keeps most of its own pale earth under a country's tint, or it takes on a colour no road has. The border's line
    // still crosses it.
    if mark.a > 0. && (own.hex.w&63u) != 0u {
        let road = course(p-middle(own.at),own.hex,wonder_of(own.hex),0.,1./zoom,from_walls(p-middle(own.at),own.hex));
        let bed = road.on*(1.-smoothstep(road.half_,road.half_+1.5,road.way-1.8*road.meets));
        mark *= 1.-.75*bed*(1.-smoothstep(.5,.85,mark.a));
    }
    mark += hidden_line(vec3(p,v.at.z))*(1.-mark.a);
    // Fine unevenness of the paint itself.
    let e = raw_swell(p*.31);
    let g = raw_swell(p*.83);
    let slope_ = normalize(lie.xyz*2.-1.);
    let ease = eased(slope_,lie.w);
    var n = normalize(ease.xyz+(vec3(e.z,e.y,0.)*.16+vec3(g.z,g.y,0.)*.10)*min(1.,.35*zoom));
    var base = c.rgb+in_the_wind(p,kept,dx,dy,own.hex,zoom)*dot(c.rgb,vec3(.3,.6,.1));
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
        let open = select(1.,smoothstep(1.,5.,from_river(here,half_river(here))),here.half_width > 0.);
        if here.inland < 3.6 && here.inland > -15.9 && open > 0. {
            var surf = surf_at(p,here,live,zoom);
            // It goes round a wonder's isles.
            if wonder_of(own.hex) != 0u { surf.x *= 1.-(1.-c.a)*smoothstep(.8,1.6,-here.inland); }
            let film = surf.y*(1.-c.a)*open;
            base = mix(base,base*.8+vec3(.10,.16,.15),.6*film);
            base *= 1.+.045*surf.z*open;
            let foam = mix(vec3(.80,.79,.74),vec3(.93,.96,.94),seen);
            base = mix(base,foam,surf.x*open*mix(.4,.88,seen));
            gloss = max(c.a,.8*film)*(1.-.7*surf.x);
        }
    }
    // The sunny side of a sand hill is painted pale, for warm light. Where the view puts it in the shade it takes on the brown of
    // the hill's other side, or it looks like grey rock.
    let sand = smoothstep(.01,.06,base.r-base.g)*smoothstep(.0,.25,dot(slope_.xy,normalize(board.sun.xy)));
    base *= mix(vec3(1.),vec3(1.06,.985,.89),sand*ease.w/6.);
    var color = lit(base*base,n,vec3(p,v.at.z+ease.w),v.clip.xy,mix(.9,.34,gloss),.03,1.);
    let fogs = fogs_on(p,own);
    let veil = fogs.x;
    if veil > 0. {
        color = mix(color,fog(vec3(p,v.at.z)),veil);
        // A country's border shows through the fog, and its tint fades into it, but no mark waits for land just found.
        mark *= 1.-fogs.y*(1.-smoothstep(.5,.85,mark.a));
    }
    return vec4(mark.rgb+color*(1.-mark.a),1.-veil);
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
