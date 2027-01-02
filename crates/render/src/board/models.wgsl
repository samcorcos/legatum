// Everything solid that stands on the board, after light.wgsl and ground_shared.wgsl.
@group(3) @binding(0) var paint: texture_2d<f32>;
// A row for each pose, three texels a bone.
@group(3) @binding(1) var poses: texture_2d<f32>;
// The sheet of the coarser copy that this one grows out of. Without one, its own.
@group(3) @binding(2) var coarser: texture_2d<f32>;
// Optional linear material sheet: tangent normal xy in RG, metallic in B, roughness in A (never 0). 1x1 placeholder when absent.
@group(3) @binding(3) var material: texture_2d<f32>;
// The material sheet of the coarser copy that this one grows out of. Without one, its own or 1x1 placeholder.
@group(3) @binding(4) var coarser_material: texture_2d<f32>;

@group(1) @binding(0) var heights: texture_2d<f32>;
// `land::MARGIN`.
const MARGIN = 48.;
// How far below the ground whatever sinks into it ends, with room for the ground's own triangles, which may lie a little low.
const UNDER = 2.5;
// A place on something that stands on the land, as it sinks into it on the way to the Empire map: each part goes down as far as
// it stands up, so that a wood or a town lies down as a whole.
fn into_land(p: vec3f) -> vec3f {
    if board.empire.y <= 0. { return p; }
    let ground = textureSampleLevel(heights,clamped,(p.xy+MARGIN)/vec2f(textureDimensions(heights)),0.).x;
    return vec3(p.xy,mix(p.z,ground-UNDER,board.empire.y));
}

// One of the roofs picked in towns::fires, from the middle of the town.
fn roof_at(fires: u32, i: u32) -> vec2f {
    let one = fires>>(3u+9u*i);
    return (vec2(f32(one&31u)/31.,f32((one>>5u)&15u)/15.)-.5)*60.;
}
// `works::PILLAGED`: not a town's fires, but a work burnt from end to end.
const PILLAGED = 7u;
// `scatter::TREE`: a tree, which burns with nothing and shows the page's marks.
const TREE = 6u;
// `works::GIFTS`: an Ancient Ruin, whose gold and lit door catch the eye until it is claimed.
const GIFTS = 5u;
// `works::SNOWY`: a mine, a quarry or a byre in cold country, with snow on its ledges and roofs.
const SNOWY = 32u;
// `campfire::CAMP`: a Barbarian Camp in sight, lit by the fire in its hearth.
const CAMP = 24u;
// `wonders::WATER`: a natural wonder, whose falls and rapids move.
const WATER = 13u;
// `landmarks::PLOT`: a wonder on its plain plot, on land the seat does not know.
const PLOT = 8u;
// `landmarks::WATER`: a wonder somebody built, whose corners say where it has water. It stirs (`stirred`) where the second row is not 0.
const BASIN = 14u;
// `scatter::PROP`: something small that belongs to the ground, and goes into the fog of war as a tree does.
const PROP = 16u;

struct Corner {
    @location(0) p: vec3f,
    // The direction, then how open it lies to the sky.
    @location(1) n: vec4f,
    @location(2) uv: vec2f,
    // The share of the owner's colour, the gloss, the share of the land's own colour, then whether the land shows through
    // the picture too, where that is clear.
    @location(3) extra: vec4f,
}
struct Hold { @location(4) bones: vec4u, @location(5) shares: vec4f }
struct Stand {
    // Its foot and its scale.
    @location(6) at: vec4f,
    // Radians clockwise from above.
    @location(7) turn: f32,
    // Its two poses. What doesn't bend has its fires here, as `towns::fires` packs them.
    @location(8) rows: vec2u,
    // The owner's colour, then how far it is from the first row to the second. What doesn't bend has no rows, and takes
    // this much of its look from the ground instead.
    @location(9) owner: vec4f,
    // Multiplies its paint, half for no change. Then 1 in sight, 0 for what is only remembered. What bends has the ground
    // it has covered in the first two instead (`march::rolled`), and how it leans in the third (`leant`). The last says,
    // between half and 1, how much shows of an aircraft that comes or goes (`flight::Air`).
    @location(10) tint: vec4f,
    // What doesn't bend has the wind here (`wind::give`), or how far a work's parts are (`works::moved`).
    @location(11) blend: vec4u,
    // How a boat tips on the swell (`afloat::ride`), an aircraft banks (`flight::Air`) or a piece leans (`leant`). On a town of tall
    // buildings, its windows (`windows::Windows::of`).
    // Then how far it has grown out of its coarser copy, 1 for all the way, and how far a copy below that grows has sunk.
    // On what bends, how much of all its finer detail shows (`CLEAR`).
    @location(12) tip: vec4f,
}
// Where a corner of a finer copy starts, on its coarser one. Both as `Corner` has them, not unpacked, since a device need take no more
// than 16 inputs. The last byte is not the land's: it says how late in the growth a corner of a town goes, and on a unit, whether the corner
// grows out of a point or shrinks into one.
struct From { @location(13) p: vec3u, @location(14) look: vec3u }
// The bones and the shares of that place, as `Hold` has them.
struct FromHold { @location(15) hold: vec2u }
// Kept to six locations: with seven or more, Intel Gen12 (UHD 770) draws occasional triangles nondeterministically
// across identical frames.
struct Solid {
    // The same to the last bit in both draws of what is half there (`Models::draw_fading`).
    @invariant @builtin(position) clip: vec4f,
    @location(0) p: vec3f,
    @location(1) n: vec4f,
    @location(2) uv: vec2f,
    @location(3) extra: vec4f,
    // The middle of what it stands on, then the wind's pale-leaf factor (`ruffled`).
    @location(4) @interpolate(flat) foot: vec4f,
    // Flat per-instance fields packed into one slot: owner rgb (unorm8x4), tint (unorm8x4), fires, and town windows (u16x2).
    @location(5) @interpolate(flat) packed: vec4u,
}
// The same for what grows. It has a shader of its own, since every pixel of everything else would pay for what this one carries more.
struct Growing {
    @invariant @builtin(position) clip: vec4f,
    // Then how much of its paint is its own by now, and the rest its coarser copy's, whose place on the sheet comes after its own.
    @location(0) p: vec4f,
    @location(1) n: vec4f,
    @location(2) uv: vec4f,
    @location(3) extra: vec4f,
    @location(4) @interpolate(flat) foot: vec4f,
    @location(5) @interpolate(flat) packed: vec4u,
}
fn turned(p: vec3f, a: f32) -> vec3f {
    let c = cos(a);
    let s = sin(a);
    return vec3(c*p.x-s*p.y,s*p.x+c*p.y,p.z);
}
fn bone(k: u32, row: u32) -> mat3x4f {
    let at = vec2(k*3u,row);
    return mat3x4f(textureLoad(poses,at,0),textureLoad(poses,at+vec2(1u,0u),0),textureLoad(poses,at+vec2(2u,0u),0));
}
fn between(k: u32, rows: vec2u, part: f32) -> mat3x4f {
    return bone(k,rows.x)*(1.-part)+bone(k,rows.y)*part;
}
// How a bone stands that is no wheel and no belt.
fn pose(k: u32, s: Stand) -> mat3x4f {
    let part = f32(s.blend.y)/255.;
    let moving = between(k,s.rows,s.owner.w);
    if s.blend.x == 0u { return moving; }
    // It stands in pose zero, or in the last rows: two of breath (idle::prepare), or a clip that goes round.
    let count = s.blend.w;
    let end = textureDimensions(poses).y;
    var rest = vec2u(0u);
    var share = part;
    if count == 1u { rest = vec2(end-2u,end-1u); }
    if count > 1u {
        let step = s.blend.y*count;
        rest = end-count+vec2(step>>8u,((step>>8u)+1u)%count);
        share = f32(step&255u)/256.;
    }
    let weight = f32(s.blend.x)/255.;
    return moving*(1.-weight)+between(k,rest,share)*weight;
}
// The same for a pack whose wheels or belts rest where its march left them. It has a row of those where `pose` looks for how many rows
// its clip has, so it stands in pose zero.
fn hauled(k: u32, s: Stand) -> mat3x4f {
    let gun = s.blend.z != 0u;
    let part = f32(s.blend.y)/255.;
    if gun && s.tint.x == 0. {
        // Where the march left it, then as the shot or the fall moves it.
        let left = between(k,s.blend.zw,part);
        let moving = between(k,s.rows,s.owner.w);
        return mat4x4f(left[0],left[1],left[2],vec4f(0.,0.,0.,1.))*moving;
    }
    if gun && k == 2u {
        // Turn about the axle first, then follow the carriage through recoil or a fall.
        let wheel = between(k,s.blend.zw,part);
        let carriage = between(1u,s.rows,s.owner.w);
        return mat4x4f(wheel[0],wheel[1],wheel[2],vec4f(0.,0.,0.,1.))*carriage;
    }
    var own = s;
    if gun { own.blend.w = 0u; }
    return pose(k,own);
}
// Where the pose texture tells of the wheel or track of this number.
fn told(k: u32) -> vec2u { return vec2(textureDimensions(poses).x-3u*(k+1u),0u); }
// How many times round a wheel is, or by how many links a track has run. `axle` has its x, and last how many it makes on 2048
// units of ground.
fn rounds(axle: vec4f, s: Stand) -> f32 {
    let ground = u32(s.tint.x*255.+.5)+256u*u32(s.tint.y*255.+.5);
    return f32((ground*u32(axle.w))&65535u)/65536.+s.turn*axle.x*axle.w/2048.;
}
// How far a front wheel turns, in radians, and how soon: all the way at a lean of 1 in so many.
const LOCK: f32 = .5;
const STEERS: f32 = 18.;
// A wheel first turns about its axle by the ground under it, then goes where its bone does (`march::Gait::mount`). As the piece
// turns on its spot, one side goes forward and the other back.
fn wheel(k: u32, s: Stand) -> mat3x4f {
    let at = told(k);
    let axle = textureLoad(poses,at,0);
    let part = textureLoad(poses,at+vec2(1u,0u),0);
    if part.y != 0. { return hauled(u32(part.x),s); }
    let a = 6.2831853*rounds(axle,s);
    let c = cos(a);
    let n = sin(a);
    // Its top goes forward, which is y.
    let spin = mat4x4f(
        vec4(1.,0.,0.,0.),
        vec4(0.,c,n,axle.y-c*axle.y-n*axle.z),
        vec4(0.,-n,c,axle.z+n*axle.y-c*axle.z),
        vec4(0.,0.,0.,1.));
    if part.z == 0. { return spin*hauled(u32(part.x),s); }
    // It steers into the corner that the piece leans out of (`lean`), about its own middle.
    let into = clamp(STEERS*dot(s.tip.xy,turned(vec3(1.,0.,0.),s.turn).xy),-1.,1.)*LOCK*part.z;
    let e = cos(into);
    let f = sin(into);
    let steered = mat4x4f(
        vec4(e,f,0.,axle.x-e*axle.x-f*axle.y),
        vec4(-f,e,0.,axle.y+f*axle.x-e*axle.y),
        vec4(0.,0.,1.,0.),
        vec4(0.,0.,0.,1.));
    return spin*steered*hauled(u32(part.x),s);
}
// A track keeps its shape, and its paint runs along it by the same ground: how far back in the sheet a corner looks.
fn run(h: Hold, s: Stand) -> vec2f {
    if h.bones.x < 128u { return vec2f(0.); }
    let at = told(h.bones.x-128u);
    let part = textureLoad(poses,at+vec2(1u,0u),0);
    if part.y == 0. { return vec2f(0.); }
    return part.zw*fract(rounds(textureLoad(poses,at,0),s));
}
fn bent(h: Hold, s: Stand) -> mat3x4f {
    var m = mat3x4f();
    for (var i = 0; i < 4; i++) {
        if h.shares[i] == 0. { continue; }
        let k = h.bones[i];
        if k >= 128u { m += h.shares[i]*wheel(k-128u,s); } else { m += h.shares[i]*hauled(k,s); }
    }
    return m;
}
// Without wheels, tracks or belts (`Loaded::simple`). In one program with them, the graphics compiler runs out of registers and every
// corner of every soldier pays for it.
fn bent_simply(h: Hold, s: Stand) -> mat3x4f {
    var m = mat3x4f();
    for (var i = 0; i < 4; i++) {
        if h.shares[i] == 0. { continue; }
        m += h.shares[i]*pose(h.bones[i],s);
    }
    return m;
}
fn placed(p: vec3f, s: Stand) -> vec3f { return s.at.xyz+turned(p*s.at.w,s.turn); }
fn solid(w: vec3f, n: vec3f, c: Corner, s: Stand) -> Solid {
    let packed = vec4u(pack4x8unorm(vec4(s.owner.rgb,0.)),pack4x8unorm(s.tint),0u,0u);
    return Solid(board.view*vec4(w,1.),w,vec4(turned(n,s.turn),c.n.w),c.uv,c.extra,vec4(s.at.xyz,1.),packed);
}
// How deep in the fog of war a place on a tree or a prop is. Seen from the side, what stands up out of it is clear,
// but on land just found it comes out with its ground. Now, then at rest, as `fogs_on`.
fn fogs_on_growth(p: vec3f, foot: vec3f) -> vec2f {
    let steep = smoothstep(.4,.75,normalize(board.eye-p).z);
    let clear = mix(1.-smoothstep(1.,7.,p.z-foot.z),1.,steep);
    let own = near(p.xy);
    return fogs_on(p.xy,own)*vec2(max(clear,smoothstep(0.,.4,late(own.hex))),clear);
}
// The herd of a pillaged pasture, which `extra.w` marks in the works' own pack: nothing there is painted clear.
fn driven_off(c: Corner, s: Stand) -> bool { return (s.rows.x&7u) == PILLAGED && c.extra.w > .5; }
// A place on a land work or a built wonder, or with `w` 0 a direction, gone with the part it belongs to. Everything else
// stays: of what is drawn here only a work at work and a wonder with boats have a second row.
fn worked(v: vec4f, c: Corner, s: Stand) -> vec3f {
    let part = u32(c.extra.w*255.+.5)&127u;
    var p = v.xyz;
    if s.blend.x == 0u && s.blend.w != 0u && part != 0u {
        p = v*between(part,s.blend.zw,f32(s.blend.y)/255.);
    }
    // Turn the moving skiff, its shadow and its normals with the loose pens.
    return vec3(select(p.x,-p.x,s.tip.w < 0.),p.yz);
}
// How much of a corner's growth is done: of its place, then of its look. The look follows, so that what comes through the coarser surface
// still looks like it.
fn growth(done: f32) -> vec2f {
    let place = smoothstep(0.,1.,done);
    return vec2(place,smoothstep(.3,1.,place));
}
// In a town some corners begin later than others, and each takes this much of the time. A unit grows all at once: where the corners of one
// large triangle were at different stages, its two copies came apart at a bent elbow or hem.
const TAKES: f32 = .4;
// A corner on its way from `f`.
struct Grown { c: Corner, uv: vec2f, p: vec3f, n: vec3f, share: vec2f }
// Of the two copies, one hides behind the other: first the finer, at the end the coarser. Neither lies all under the other, with its
// thin parts, its dips and its bent limbs, so the one that hides goes back from the eye, each place along its own line of sight. That
// moves nothing on the screen. At every moment one of the two stays where it is: with both of them behind their places, the back
// of a shield or the inside of a body would come out in front.
// It goes far soon: while bits of both show side by side, the contact shade takes the steps between them for hollows, and makes grey dots.
const HIDES: f32 = 4.;
// They never lie at one depth, or both would show on somebody who fades.
const APART: f32 = .05;
// What faces away from the eye goes back too while the two change places, or the inner side of thin cloth would come through the outer one.
const LINING: f32 = .6;
// How far back a place of a unit goes.
fn hidden(coarser: bool, n: vec3f, p: vec3f, done: f32) -> f32 {
    let first = done < .5;
    let back = select(0.,APART+HIDES*abs(1.-2.*done),first != coarser);
    return back+LINING*4.*done*(1.-done)*smoothstep(0.,.3,dot(n,normalize(p-board.eye)));
}
// What grows out of a point has done so by the middle, and what shrinks into one begins there: each while its copy hides. Else there
// would be a hole in both. The look goes by the unit's own time, so that both copies look alike as they change places.
fn growth_of_unit(coarser: bool, alone: bool, done: f32) -> vec2f {
    let own = select(done,select(min(2.*done,1.),max(2.*done-1.,0.),coarser),alone);
    return vec2(growth(own).x,growth(done).y);
}
fn grown(c: Corner, f: From, s: Stand, share: vec2f) -> Grown {
    let n = unpack4x8snorm(f.look.x);
    let extra = unpack4x8unorm(f.look.z);
    var g = Grown(c,unpack2x16unorm(f.look.y),bitcast<vec3f>(f.p),n.xyz,share);
    g.c.n.w = mix(abs(n.w),c.n.w,g.share.y);
    g.c.extra = vec4(mix(extra.xyz,c.extra.xyz,g.share.y),c.extra.w);
    return g;
}
fn shows_growth(v: Solid, g: Grown) -> Growing {
    return Growing(v.clip,vec4(v.p,g.share.y),v.n,vec4(v.uv,g.uv),v.extra,v.foot,v.packed);
}
// A copy below the one that grows goes in along its own directions, so far, and then down into the ground.
const SINK: f32 = .2;
const DROP: f32 = 10.;
fn sunk(p: vec3f, n: vec3f, s: Stand) -> vec3f { return p-n*SINK*clamp(2.*s.tip.w,0.,1.); }
fn dropped(p: vec3f, s: Stand) -> vec3f { return p-vec3(0.,0.,DROP*max(2.*s.tip.w-1.,0.)); }
fn growing_corner(c: Corner, f: From, s: Stand) -> Grown {
    let late = unpack4x8unorm(f.look.z).w;
    var g = grown(c,f,s,growth((s.tip.z-late*(1.-TAKES))/TAKES));
    g.c.p = mix(g.p,c.p,g.share.x);
    g.c.n = vec4(mix(g.n,c.n.xyz,g.share.y),g.c.n.w);
    return g;
}
@vertex fn growing_still(c: Corner, s: Stand, f: From) -> Growing {
    let g = growing_corner(c,f,s);
    // A town's lighter copy is a pack of its own, which sinks into the ground (`sunk`), so nothing here has to hide.
    return shows_growth(stood(g.c,s),g);
}
@vertex fn growing_still_sun(c: Corner, s: Stand, f: From) -> @builtin(position) vec4f {
    return stood_to_sun(growing_corner(c,f,s).c,s);
}
fn stood(c: Corner, s: Stand) -> Solid {
    let p = worked(vec4(sunk(c.p,c.n.xyz,s),1.),c,s);
    var v = solid(into_land(blown(dropped(placed(p,s),s),s.at.xyz,s.blend)),worked(vec4(c.n.xyz,0.),c,s),c,s);
    v.foot.w = ruffled(s.at.xy,s.blend);
    v.extra.z = max(v.extra.z,s.owner.w);
    let fires = s.rows.x|(s.rows.y<<16u);
    let win = vec2u(max(s.tip.xy*32767.+.5,vec2(0.)));
    v.packed.z = fires;
    v.packed.w = win.x|(win.y<<16u);
    if driven_off(c,s) { v.clip = vec4(0.,0.,2.,1.); }
    if fires == TREE || fires == PROP {
        // What is lost in the fog goes back from the eye, so that it cuts no hole in a wonder that stands there.
        let gone = 30.*smoothstep(.8,1.,fogs_on_growth(v.p,v.foot.xyz).x);
        v.clip = board.view*vec4(v.p+normalize(v.p-board.eye)*gone,1.);
    }
    return v;
}
@vertex fn still(c: Corner, s: Stand) -> Solid { return stood(c,s); }
// A place or a direction, counted from its foot, as the swell tips it. So small a turn needs no sines.
// A true turn, but for its size: that grows evenly, by the length of (tip, 1).
fn tipped(p: vec3f, tip: vec2f) -> vec3f {
    let along = vec2(-tip.y,tip.x);
    return vec3(p.xy-tip*p.z+along*dot(along,p.xy)/(1.+sqrt(1.+dot(tip,tip))),p.z+dot(tip,p.xy));
}
// A place counted from its foot, as `lean.rs` has it. The stone and what is planted on it stay.
fn leant(p: vec3f, s: Stand) -> vec3f {
    let way = u32(s.tint.z*255.+.5);
    if way > 127u { return tipped(p,s.tip.xy); }
    if (way&3u) == 3u {
        // It turns about the end of its rod.
        let much = s.tip.xy*smoothstep(8.,15.,p.z);
        return vec3(p.xy-much*(p.z-20.),p.z+dot(much,p.xy));
    }
    let high = max(p.z-2.8,0.);
    // A body gives at the waist and above, hardly at the knees. A vehicle keeps its shape, and rocks over wheels that stay on the ground.
    if (way&3u) < 2u { return vec3(p.xy-s.tip.xy*high*min(high/26.,1.),p.z); }
    return vec3(p.xy-s.tip.xy*high,p.z+dot(s.tip.xy,p.xy)*smoothstep(1.,7.,high));
}
// `caravans::CUT`: a caravan with one end still in a town. What lies past its gate is pressed flat onto the line of the gate,
// so it is cut off there and stays closed, and no pixel has to be left out.
const CUT = 254u;
fn rides(p: vec3f, s: Stand) -> vec3f {
    if u32(s.tint.z*255.+.5) == CUT {
        let ends = s.tip.xy*32.;
        return into_land(s.at.xyz+turned(vec3(clamp(p.x*s.at.w,ends.x,ends.y),p.yz*s.at.w),s.turn));
    }
    return s.at.xyz+s.at.w*leant(turned(p,s.turn),s);
}
fn ridden(m: mat3x4f, c: Corner, s: Stand) -> Solid { return ridden_at(vec4(c.p,1.)*m,vec4(c.n.xyz,0.)*m,c,s); }
// A unit's shadow is its lighter copy's, and much of a finer surface lies a little below the lighter one. So as it grows it takes its light
// from a little nearer to the sun, or it would lie in its own shadow there.
const CLEAR: f32 = 1.;
fn ridden_at(p: vec3f, n: vec3f, c: Corner, s: Stand) -> Solid {
    var v = solid(rides(p,s),n,c,s);
    v.packed.x |= pack4x8unorm(vec4(0.,0.,0.,min(4.*s.tip.w,1.)));
    if u32(s.tint.z*255.+.5) != CUT { v.n = vec4(tipped(v.n.xyz,s.tip.xy),v.n.w); }
    // A lost machine is black (`lean::char`): in patches, and only a little where it touches the ground.
    let way = u32(s.tint.z*255.+.5);
    var burnt = 0.;
    if way < 128u && (way&3u) != 0u {
        let patchy = sin(c.p.x*.9+c.p.z*.7)*sin(c.p.y*.8-c.p.z*.5);
        burnt = f32(way>>2u)/31.*mix(.2,.76+.1*patchy,smoothstep(2.4,3.2,c.p.z));
    }
    v.packed.y = pack4x8unorm(vec4(vec3(128./255.*(1.-burnt)),s.tint.w));
    return v;
}
// `lean::WHOLE`.
const WHOLE = 129u;
// How deep a corner of what is half there lies in the picture. The ground is at the height `sole`.
fn sunk_back(clip: vec4f, p: vec3f, s: Stand, shown: f32, sole: f32) -> f32 {
    let way = u32(s.tint.z*255.+.5);
    // An aircraft in the air shades no ground.
    if way > 127u && way != WHOLE { return clip.z; }
    // Contact shade goes by depth alone (finish.wgsl), and would keep the print of one who is gone. So as he fades he goes back
    // from the eye, each place along its own line of sight, till he is all but flat on the ground, half gone. Nothing moves
    // on the screen. He may not go slower: the shade under a leg is as dark over a small gap as over a wide one. He keeps a
    // little of it, or no part of him would hide the parts behind it, and they would be laid over one another.
    let ground = board.eye+(p-board.eye)*max((sole+.5-board.eye.z)/(p.z-board.eye.z),1.);
    let up = max(2.*shown-1.,0.);
    // Proportional flattening brings high parts of a fallen horse down into contact-shade reach (11 units) and darkens the
    // ground beside it. Riders sink evenly (way 0) or cap height immediately (way 4 at 1.4, way 8 at 1.15) so high parts
    // never linger inside contact-shade reach. On riders, blending into a 0.012 floor (mix instead of max) keeps the capped
    // paths (way 4 and way 8) concave and strictly increasing instead of adding a convex corner at the floor, avoiding the
    // mid-fade saddle/blanket clipping seen with a hard floor clamp. Non-riders keep the original max(left, 0.03) floor.
    let high = max(p.z-sole,.1);
    let cap = select(1.4,1.15,way == 8u);
    let sunk = select(1.-40.*(1.-shown)/high,min(1.,cap*up/high),way == 4u || way == 8u);
    let ridden = (way&3u) == 0u;
    let left = select(up*up,sunk,ridden);
    let flat_on = board.view*vec4(ground,1.);
    let kept = select(max(left,.03),mix(.012,1.,max(left,0.)),ridden);
    return mix(flat_on.z/flat_on.w*clip.w,clip.z,kept);
}
@vertex fn bending(c: Corner, h: Hold, s: Stand) -> Solid {
    var v = ridden(bent(h,s),c,s);
    v.uv -= run(h,s);
    v.clip.z = faded_back(v.clip,v.p,s);
    return v;
}
// Where one who fades is on his way back from the eye.
fn faded_back(clip: vec4f, p: vec3f, s: Stand) -> f32 {
    let shown = (s.tint.w*255.-128.)/127.;
    if shown >= 0. && shown < 1. {
        // The ground is at the height of his soles (`rings::STONE`), and the water above the keel (`afloat::DRAFT`).
        let sole = s.at.z+select(2.772,4.072,u32(s.tint.z*255.+.5) == WHOLE)*s.at.w;
        return sunk_back(clip,p,s,shown,sole);
    }
    return clip.z;
}
// Whatever has no bones, half there: siege gear beside whoever goes aboard or out of sight. The third of its tint is no colour here.
@vertex fn still_fading(c: Corner, s: Stand) -> Solid {
    var v = stood(c,s);
    v.packed.y = pack4x8unorm(vec4(vec3(128./255.),s.tint.w));
    v.clip.z = sunk_back(v.clip,v.p,s,(s.tint.w*255.-128.)/127.,s.at.z);
    return v;
}
@vertex fn bending_simply(c: Corner, h: Hold, s: Stand) -> Solid { return ridden(bent_simply(h,s),c,s); }
fn stood_to_sun(c: Corner, s: Stand) -> vec4f {
    if driven_off(c,s) { return vec4(0.,0.,2.,1.); }
    return board.sun_view*vec4(into_land(blown(dropped(placed(worked(vec4(sunk(c.p,c.n.xyz,s),1.),c,s),s),s),s.at.xyz,s.blend)),1.);
}
fn from_hold(f: FromHold) -> Hold {
    return Hold((vec4(f.hold.x)>>vec4(0u,8u,16u,24u))&vec4(255u),unpack4x8unorm(f.hold.y));
}
// It moves as the place it starts from, then more and more as itself. Most corners hang on the same bones in both.
fn grown_up(c: Corner, f: From, own: mat3x4f, was: mat3x4f, s: Stand) -> Growing {
    // The coarser copy's corners start under an open sky of less than nothing.
    let coarser = unpack4x8snorm(f.look.x).w < 0.;
    let alone = unpack4x8unorm(f.look.z).w > .5;
    var g = grown(c,f,s,growth_of_unit(coarser,alone,s.tip.z));
    let p = mix(vec4(g.p,1.)*was,vec4(c.p,1.)*own,g.share.x);
    let n = mix(vec4(g.n,0.)*was,vec4(c.n.xyz,0.)*own,g.share.y);
    g.c.p = mix(g.p,c.p,g.share.x);
    var v = ridden_at(p,n,g.c,s);
    let back = hidden(coarser,normalize(v.n.xyz),v.p,s.tip.z);
    let behind = board.view*vec4(v.p+normalize(v.p-board.eye)*back,1.);
    v.clip.z = behind.z/behind.w*v.clip.w;
    return shows_growth(v,g);
}
fn same(a: Hold, b: Hold) -> bool { return all(a.bones == b.bones) && all(a.shares == b.shares); }
@vertex fn growing(c: Corner, h: Hold, s: Stand, f: From, k: FromHold) -> Growing {
    let from_h = from_hold(k);
    let own = bent(h,s);
    var was = own;
    if !same(h,from_h) { was = bent(from_h,s); }
    var v = grown_up(c,f,own,was,s);
    v.uv -= vec4(run(h,s),run(from_h,s));
    v.clip.z = faded_back(v.clip,v.p.xyz,s);
    return v;
}
@vertex fn growing_simply(c: Corner, h: Hold, s: Stand, f: From, k: FromHold) -> Growing {
    let from_h = from_hold(k);
    let own = bent_simply(h,s);
    var was = own;
    if !same(h,from_h) { was = bent_simply(from_h,s); }
    return grown_up(c,f,own,was,s);
}
@vertex fn still_sun(c: Corner, s: Stand) -> @builtin(position) vec4f { return stood_to_sun(c,s); }
fn bent_to_sun(c: Corner, h: Hold, s: Stand) -> vec4f { return board.sun_view*vec4(rides(vec4(c.p,1.)*bent(h,s),s),1.); }
@vertex fn bending_sun(c: Corner, h: Hold, s: Stand) -> @builtin(position) vec4f { return bent_to_sun(c,h,s); }
// The sun's picture knows nothing half there, so what fades leaves out more and more of its texels, in a fixed grain. A place reads
// sixteen of them (`sun_on`), and finds a shadow that is as much paler. It pales well before he does: the land shows through him, and
// what of his shadow lies under him would be a dark patch on his body.
struct Paling {
    @builtin(position) clip: vec4f,
    @location(0) @interpolate(flat) shown: f32,
}
@vertex fn paling_sun(c: Corner, h: Hold, s: Stand) -> Paling {
    return Paling(bent_to_sun(c,h,s),(s.tint.w*255.-128.)/127.);
}
@vertex fn still_paling_sun(c: Corner, s: Stand) -> Paling {
    return Paling(stood_to_sun(c,s),(s.tint.w*255.-128.)/127.);
}
@fragment fn half_there(v: Paling) { if pow(max(v.shown,0.),6.) <= dither(v.clip.xy) { discard; } }
@vertex fn bending_simply_sun(c: Corner, h: Hold, s: Stand) -> @builtin(position) vec4f {
    return board.sun_view*vec4(rides(vec4(c.p,1.)*bent_simply(h,s),s),1.);
}
// How black the fires have left a place, `at` from the town's middle.
fn charred(fires: u32, at: vec3f) -> f32 {
    let grown = fires&7u;
    if grown == PILLAGED {
        // All of a work burns, some of it only singed.
        return mix(.72,1.,smoothstep(.25,.6,speck(at.xy*.4+at.z)))*mix(.7,.9,smoothstep(.4,1.4,at.z));
    }
    let ragged = 3.2*(speck(at.xy*.55)-.5)+1.6*(speck(at.xy*1.7+at.z)-.5);
    var black = 0.;
    for (var i = 0u; i < max(grown,2u)-1u; i++) {
        let spot = roof_at(fires,i);
        let far = distance(at.xy,spot)+ragged;
        black = max(black,1.-smoothstep(.45,1.,far/select(7.5,5.,grown == 1u)));
    }
    // Roofs and walls burn. The ground between them is only sooty.
    return black*mix(.4,1.,smoothstep(.6,1.6,at.z));
}
// How far level ground runs, at this distance, from one pixel to the next: right for 0, up for 1. What stands on the land takes
// the land's paint as fine as the land itself shows it, whichever way its own sides lean.
fn level_step(way: i32, v: Solid) -> vec2f {
    let ray = v.p-board.eye;
    let one = normalize(transpose(board.view)[way].xyz)/(v.clip.w*board.reach.w);
    return (one-ray*one.z/ray.z).xy;
}
// The light that a town's fires throw on the walls round them, and what still glows in the black roofs.
fn firelight(fires: u32, at: vec3f, n: vec3f, paint: vec3f, black: f32) -> vec3f {
    let grown = fires&7u;
    if grown < 2u || grown == PILLAGED { return vec3(0.); }
    var light = 0.;
    for (var i = 0u; i < grown-1u; i++) {
        let to = vec3(roof_at(fires,i),2.5)-at;
        let far = length(to);
        light += max(dot(n,to)/far+.25,0.)*(1.-smoothstep(2.,11.,far));
    }
    let hot = smoothstep(.62,.8,speck(at.xy*2.1+at.z*1.3))*black*(1.-black)*4.;
    // It strikes the walls. The roofs, which are above it, catch little.
    return min(light,1.)*mix(.75,.2,max(n.z,0.))*(paint+.03)*vec3(1.,.42,.12)+hot*vec3(.32,.08,.01);
}
// The warm light on a ruin's gold, `at` from the hex's middle: a steady sheen, and every few seconds a soft gleam that
// passes over it. The clock stands at 0 when nothing may move, and then the gleam is away.
fn gilt(shine: f32, at: vec3f, foot: vec3f, paint: vec3f) -> vec3f {
    let own = fract(board.seconds/7.+chance(floor(foot.xy)));
    // Not pow(), which gives no number for a base below 0 on some graphics chips: the ruin was black there.
    let away = (at.x+.5*at.z-mix(-40.,220.,own))/9.;
    let gleam = exp(-away*away)*f32(board.seconds > 0.);
    // The door is lit from inside. Bronze and stone only shine by daylight.
    let lamp = smoothstep(.95,.99,shine);
    return smoothstep(.85,.9,shine)*(paint*(.35+.5*lamp)+vec3(1.,.86,.45)*.8*gleam*(1.-lamp));
}
// How white a wonder's water is, `at` across and along its way in units, `run` further down it than when the clock stood.
fn rushing(at: vec2f, run: f32, fine: vec2f, pixel: f32) -> f32 {
    // Threads thinner than a pixel show as their middle tone.
    let clear = 1.-smoothstep(vec2(.5),vec2(1.3),pixel*fine);
    let broad = mix(.5,speck(vec2(at.x*fine.x,(at.y-run)*fine.x*.11)),clear.x);
    return mix(broad,speck(vec2(at.x*fine.y+7.,(at.y-1.6*run)*fine.y*.1)),.45*clear.y);
}
// The paint of a wonder's water, whose place on the sheet is its place on its own way (`STRIP` in wonder_kit.py): white
// threads down a fall, and foam that breaks over blue in the rapids.
fn water_paint(uv: vec2f, falls: bool, live: bool, pixel: f32) -> vec3f {
    let at = uv*128.;
    let run = select(0.,board.seconds,live);
    let threads = rushing(at,7.*run,vec2(1.1,2.9),pixel);
    let foam = rushing(at*vec2(1.,3.4),6.*run,vec2(.7,1.7),pixel);
    let fall = mix(vec3(.27,.40,.45),vec3(.93,.96,.95),smoothstep(.28,.62,threads));
    return select(mix(vec3(.13,.235,.24),vec3(.60,.70,.68),.75*smoothstep(.44,.84,foam)),fall,falls);
}
// The paint of a built wonder's water, whose `mark` landmark_water.py gives it: its own, with light that slides along a canal or a
// basin and threads that run down a spillway. It moves both ways about its own tone, so that far off it is only itself.
fn stirred(own: vec3f, mark: f32, p: vec3f, foot: vec3f, turn: f32, pixel: f32) -> vec3f {
    if mark < .5 { return own; }
    let rel = p.xy-foot.xy;
    let c = cos(turn);
    let s = sin(turn);
    let local = vec2(c*rel.x+s*rel.y,-s*rel.x+c*rel.y);
    if mark > 254.5 {
        return own*(1.+1.1*(rushing(vec2(local.x,-p.z),5.*board.seconds,vec2(1.1,2.9),pixel)-.5));
    }
    let painted = mark > 127.5;
    let bearing = 6.2831853/127.*(mark-select(1.,128.,painted));
    let way = vec2(cos(bearing),sin(bearing));
    let at = vec2(dot(local,vec2(-way.y,way.x)),dot(local,way));
    // Two sets of ripples, one a little across the other, so that the light breaks up instead of sliding by whole.
    let one = rushing(at*vec2(1.,2.6),1.7*board.seconds,vec2(.62,1.5),pixel);
    let two = rushing((at+vec2(.22*at.y,31.))*vec2(1.,2.2),-.8*board.seconds,vec2(.5,1.3),pixel);
    // It dies away before it is too far off to be seen (`landmarks::stirs`).
    let light = (one+two-1.)*(1.-smoothstep(1.1,1.6,pixel));
    let wet = select(1.,smoothstep(0.,.012,own.b-own.r),painted);
    // Pale water catches less of it, or it would flare.
    return own*(1.+wet*(.4*light+.75*(1.-own.g)*smoothstep(.16,.42,light)));
}
// Perturb geometric normal `n` by tangent-space slope `lean` reconstructed from screen-space derivatives,
// keeping Solid/Growing at <= 6 interpolators (Intel UHD 770 Gen12 determinism rule).
fn leaning(n: vec3f, p: vec3f, uv: vec2f, lean: vec2f) -> vec3f {
    let across = dpdx(p);
    let down = dpdy(p);
    let a = dpdx(uv);
    let b = dpdy(uv);
    let one = cross(down,n);
    let two = cross(n,across);
    let u = one*a.x+two*b.x;
    let v = one*a.y+two*b.y;
    let size = max(dot(u,u),dot(v,v));
    if size <= 1e-12 { return n; }
    return normalize(n+(u*lean.x+v*lean.y)*sign(dot(across,one))/sqrt(size));
}
fn mat_normal(n: vec3f, p: vec3f, uv: vec2f, rg: vec2f, amt: f32) -> vec3f {
    let xy = rg*2.-1.;
    let nz = max(sqrt(max(1.-dot(xy,xy),0.)),.25);
    return leaning(n,p,uv,xy/nz*amt);
}
fn coloured(v: Solid) -> vec4f { return coloured_by(v,textureSample(paint,repeated,v.uv),v.uv,1.,false); }
@fragment fn growing_color(v: Growing) -> @location(0) vec4f {
    let solid = Solid(v.clip,v.p.xyz,v.n,v.uv.xy,v.extra,v.foot,v.packed);
    return coloured_by(solid,mix(textureSample(coarser,repeated,v.uv.zw),textureSample(paint,repeated,v.uv.xy),v.p.w),v.uv.zw,v.p.w,true);
}
fn coloured_by(v: Solid, own: vec4f, coarse_uv: vec2f, blend: f32, growing: bool) -> vec4f {
    let c = coloured_whole(v,own,coarse_uv,blend,growing);
    if board.empire.z <= 0. { return c; }
    // It goes over to paper together with the land it stands on.
    let paint = stored(v.p.xy,level_step(0,v),level_step(1,v));
    return vec4(mix(c.rgb,paper_at(paint,marks_at(v.p.xy)),board.empire.z*c.a),c.a);
}
fn coloured_whole(v: Solid, own: vec4f, coarse_uv: vec2f, blend: f32, growing: bool) -> vec4f {
    let whose = unpack4x8unorm(v.packed.x);
    let owner = whose.rgb;
    let raw_tint = unpack4x8unorm(v.packed.y);
    let tint = vec4(raw_tint.rgb*v.foot.w,raw_tint.w);
    let fires = v.packed.z;
    let foot = v.foot.xyz;
    var n = normalize(v.n.xyz);
    let through = max(v.extra.z,v.extra.w*(1.-own.a));
    var c = own.rgb;
    c = mix(c,c*pow(owner,vec3(2.2)),v.extra.x)*tint.rgb*1.9921875;
    var fire = vec3(0.);
    if fires == WATER {
        let wet = water_paint(v.uv,v.extra.x > .75,tint.w > .5,1./(v.clip.w*board.reach.w));
        c = select(own.rgb,wet,v.extra.x > .25);
    } else if (fires&65535u) == BASIN {
        c = own.rgb;
        if (fires&0x10000u) != 0u {
            let turn = f32((fires>>17u)&1023u)*(6.2831853/1024.);
            c = stirred(c,v.extra.x*255.,v.p,foot,turn,1./(v.clip.w*board.reach.w));
        }
    } else if fires == GIFTS {
        if tint.w > .5 { fire = gilt(v.extra.y,v.p-foot,foot,c); }
    } else if fires == SNOWY {
        let lies = smoothstep(.55,.85,n.z)*smoothstep(.3,.5,speck(v.p.xy*.45)+.25*speck(v.p.xy*1.7)-.12);
        c = mix(c,vec3(.66,.71,.73),.9*lies);
    } else if (fires&0xffffu) == CAMP {
        let turn = f32((fires>>16u)&7u)*1.0471976;
        fire = camp_light(v.p-foot,n,c,turn,camp_luck(foot.xy))*f32(fires>>19u)/255.;
    } else if fires != 0u && fires != TREE && fires != PLOT && fires != PROP {
        let black = charred(fires,v.p-foot);
        // Soot is grey, whatever it lies on.
        let soot = mix(vec3(dot(c,vec3(.3,.6,.1))),c,select(1.,.45,(fires&7u) == PILLAGED));
        if tint.w > .5 { fire = firelight(fires,v.p-foot,n,c,black); }
        c = mix(c,soot*.09+vec3(.006,.005,.0045),black);
        if (fires&7u) == PILLAGED { c = mix(c,vec3(dot(c,vec3(.3,.6,.1))),.45); }
    }
    if tint.w < .5 { c = washed(c); }
    if through > .002 {
        // The land's paint is already as this seat sees it.
        let land = stored(v.p.xy,level_step(0,v),level_step(1,v));
        c = mix(c,land.rgb*land.rgb,through);
        n = normalize(mix(n,vec3(0.,0.,1.),through));
    }
    let sun_p = v.p+board.sun*(CLEAR*whose.w);
    let open = max(v.n.w,0.);
    let base_rough = mix(.86,.32,v.extra.y);
    let base_spec = mix(.03,.05,v.extra.y);
    let has_fine = textureDimensions(material).x > 1u;
    let has_coarse = growing && textureDimensions(coarser_material).x > 1u;
    var shade = vec3(0.);
    if !growing {
        if has_fine {
            let mat = textureSample(material,repeated,v.uv);
            let amt = 1.-through;
            let fine = mat_normal(n,v.p,v.uv,mat.xy,amt);
            shade = lit_pbr(c,n,fine,sun_p,v.clip.xy,mix(base_rough,mat.a,amt),mat.b*amt,open);
        } else {
            shade = lit(c,n,sun_p,v.clip.xy,base_rough,base_spec,open);
        }
    } else if has_fine && has_coarse {
        let fine_mat = textureSample(material,repeated,v.uv);
        let coarse_mat = textureSample(coarser_material,repeated,coarse_uv);
        let amt = 1.-through;
        let fine_n = mat_normal(n,v.p,v.uv,fine_mat.xy,amt);
        let coarse_n = mat_normal(n,v.p,coarse_uv,coarse_mat.xy,amt);
        let both_n = normalize(mix(coarse_n,fine_n,blend));
        let rough = mix(base_rough,mix(coarse_mat.a,fine_mat.a,blend),amt);
        let metal = mix(coarse_mat.b,fine_mat.b,blend)*amt;
        shade = lit_pbr(c,n,both_n,sun_p,v.clip.xy,rough,metal,open);
    } else if has_fine {
        let mat = textureSample(material,repeated,v.uv);
        let amt = 1.-through;
        let fine = mat_normal(n,v.p,v.uv,mat.xy,amt);
        let shadow = sun_on(sun_p,n,v.clip.xy);
        let old = lit_sun(c,n,sun_p,shadow,base_rough,base_spec,open);
        let now = lit_pbr_sun(c,n,fine,sun_p,shadow,mix(base_rough,mat.a,amt),mat.b*amt,open);
        shade = mix(old,now,blend);
    } else if has_coarse {
        let mat = textureSample(coarser_material,repeated,coarse_uv);
        let amt = 1.-through;
        let coarse = mat_normal(n,v.p,coarse_uv,mat.xy,amt);
        let shadow = sun_on(sun_p,n,v.clip.xy);
        let old = lit_pbr_sun(c,n,coarse,sun_p,shadow,mix(base_rough,mat.a,amt),mat.b*amt,open);
        let now = lit_sun(c,n,sun_p,shadow,base_rough,base_spec,open);
        shade = mix(old,now,blend);
    } else {
        shade = lit(c,n,sun_p,v.clip.xy,base_rough,base_spec,open);
    }
    // A wood hides the marks on its ground, so its crowns take them, each where the eye would find it below.
    let mark = marks_at(mix(v.p.xy,board.eye.xy,(v.p.z-foot.z)/(v.p.z-board.eye.z)))*f32(fires == TREE);
    // The fog's edge takes trees and props too, or a wood seen from above would end in the outline of its hexes. Seen from the side
    // their crowns stand out of it: pale ones would show against the wood behind them.
    var veil = vec2(0.);
    if fires == TREE || fires == PROP { veil = fogs_on_growth(v.p,foot); }
    if fires == PLOT { veil = vec2(fog_on_plot(v.p-foot,v.p.xy)); }
    var color = shade+fire*(1.-shade);
    if tint.w < .5 && fires != PLOT { color = valley_fog_model(color,v.p,foot.xy); }
    if fires == 0u && tint.w > .5 && tint.w < 1. { return vec4(color,(tint.w*255.-128.)/127.); }
    if veil.x == 0. { return vec4(mark.rgb+color*(1.-mark.a),1.); }
    // What fog lies there only while land just found comes out of it goes under the mark, and what stays goes over it.
    let away = fog(v.p);
    let passing = max(veil.x-veil.y,0.)/max(1.-veil.y,.001);
    return vec4(mix(mark.rgb+mix(color,away,passing)*(1.-mark.a),away,veil.y),1.-veil.x);
}
@fragment fn solid_color(v: Solid) -> @location(0) vec4f { return coloured(v); }
// A town of tall buildings with a piece behind it or in it. Only this one leaves pixels out, since a chip may draw whatever does
// that more slowly. It opens in a fixed grain of the screen, so it needs no order and stands still while nothing moves.
@fragment fn town_color(v: Solid) -> @location(0) vec4f {
    // Painted first: the paint is read by how it runs on from pixel to pixel, which one that is left out may not tell.
    let color = coloured(v);
    let win = vec2u(v.packed.w&65535u,v.packed.w>>16u);
    if window(v.p,v.foot.z,win) > dither(v.clip.xy) { discard; }
    return color;
}
