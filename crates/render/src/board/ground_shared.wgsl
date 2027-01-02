// Shared board bindings, hex lookup, noise, shore, fog of war, marks and stored-page lookup,
// after light.wgsl. Included by ground.wgsl as well as models.wgsl, afloat.wgsl and fish.wgsl so
// non-ground shaders do not compile the procedural terrain-painting code.

// A hex: 0 unknown, 1 remembered or 2 in sight, with `BURNT` where its work was pillaged, `EDGE` beside land the seat does
// not know or the end of the map, `BARE_SEA` on water where nothing stands, `EARLY` under a town whose paths are worn by
// feet, `RANGE` on a mountain of a high range, and `SIGHT_EDGE` where any known neighbour has a different live-vision state. Its painted ground (`NONE` at sea). `WOOD`, `HILLS` or `PEAKS`, and four times its
// field: 1 a farm, 2 a watered farm, 3 grazing. Sixteen times its natural wonder, from 1, and 512 times
// how much of it has yet to come out of the fog (`LATE` in unveil.rs). Its roads, a bit for each edge
// from the east clockwise, with `TOWN` and `WALLED`, and 256 times its yard: which way its land work is turned, from 1, and
// eight times the work's layer in `yards`. For a town, its place among the towns' own layers, from 1.
@group(1) @binding(2) var hexes: texture_2d<u32>;
// Distance inland, distance inside a river's bank, share of shallow sea, half that river's width.
@group(1) @binding(3) var shore: texture_2d<f32>;
@group(1) @binding(4) var clamped: sampler;
@group(1) @binding(6) var repeated: sampler;
@group(2) @binding(0) var store: texture_2d_array<f32>;
// Where a page lies in the store, one square a page and one block of them a fineness.
@group(2) @binding(1) var ready: texture_2d<u32>;
@group(2) @binding(2) var marks: texture_2d<f32>;

const ACROSS = 62.35383;
const DOWN = 54.;
const LEAD = 64.;
const FINEST = 10.;
const LEVELS = 5;
const NONE = 255u;
const EDGE = 8u;
const BARE_SEA = 16u;
const EARLY = 32u;
const RANGE = 64u;
const SIGHT_EDGE = 256u;

// ---- where things are
fn middle(t: vec2i) -> vec2f { return vec2((f32(t.x)+.5*f32(t.y&1))*ACROSS,f32(t.y)*DOWN); }
fn late(hex: vec4u) -> f32 { return f32(hex.z>>9u)/127.; }
fn hex_at(t: vec2i) -> vec4u {
    let on = all(t >= vec2(0)) && all(t < vec2i(textureDimensions(hexes)));
    return select(vec4(0u,NONE,0u,0u),textureLoad(hexes,max(t,vec2(0)),0),on);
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

// ---- shore
struct Shore { inland: f32, inside: f32, shallow: f32, half_width: f32 }
fn shore_at(p: vec2f) -> Shore {
    let s = 255.*textureSampleLevel(shore,clamped,(p+vec2(31.176915,36.))/(2.*vec2f(textureDimensions(shore))),0.);
    return Shore((s.x-128.)/8.,(s.y-128.)/16.,s.z/255.,s.w/32.);
}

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
// Nearest hex cell to `p`, counting unknown hexes (unlike `near`, which skips unknown land).
fn cell_of(p: vec2f) -> vec2i {
    let row = i32(floor(p.y/DOWN));
    var best = vec2i(0);
    var dist = 1e9;
    for (var r = row; r <= row+1; r++) {
        let col = i32(floor(p.x/ACROSS-.5*f32(r&1)));
        for (var c = col; c <= col+1; c++) {
            let off = p-middle(vec2(c,r));
            let d = dot(off,off);
            if d < dist { dist = d; best = vec2(c,r); }
        }
    }
    return best;
}
// How much of the known land round a place is currently in sight, from 0 (all remembered) to 1 (all live).
fn seen_part(p: vec2f) -> f32 {
    let row = i32(round(p.y/DOWN));
    var seen = 0.;
    var known = 0.;
    for (var r = row-1; r <= row+1; r++) {
        let col = i32(round(p.x/ACROSS-.5*f32(r&1)));
        for (var c = col-1; c <= col+1; c++) {
            let off = p-middle(vec2(c,r));
            // As far as `SIGHT_REACH` in board.rs.
            let near_by = max(1.-dot(off,off)/3844.,0.);
            let share = near_by*near_by*near_by;
            let hex = hex_at(vec2(c,r)).x&3u;
            known += select(share,0.,hex == 0u);
            seen += select(0.,share,hex == 2u);
        }
    }
    return seen/max(known,.0001);
}
// Billowy low-altitude valley mist: height and directional slope toward the sun in one pass (no second noise walk).
// `octaves` is 3 on ground and 2 on remembered models to keep overdrawn forests fast on integrated GPUs.
fn mist_billow(q0: vec2f, sun2: vec2f, octaves: i32) -> vec2f {
    var q = q0*.022;
    var s = sun2;
    var v = 0.;
    var slope = 0.;
    var a = .54;
    for (var i = 0; i < octaves; i++) {
        let n = raw_swell(q);
        v += a*(.5+n.x);
        slope += a*dot(vec2(n.z,n.y),s);
        q = vec2(.8*q.x-.6*q.y,.6*q.x+.8*q.y)*2.08+vec2(17.3,-9.7);
        s = vec2(.8*s.x-.6*s.y,.6*s.x+.8*s.y);
        a *= .50;
    }
    return vec2(clamp(v,0.,1.),slope);
}
// Rolling white valley fog over remembered ground: hugs flat plains and curls softly along the live-vision border while
// hills rise clearer through the mist. Skips interior live-vision hexes and the Empire paper map.
fn valley_fog(col_in: vec3f, p3: vec3f, own_hex: u32) -> vec3f {
    let state = own_hex&3u;
    let on_edge = (own_hex&SIGHT_EDGE) != 0u;
    if state == 0u || (state == 2u && !on_edge) || board.empire.z >= 1. { return col_in; }
    let p_seen = select(0.,seen_part(p3.xy),on_edge);
    let ray = p3-board.eye;
    let t = (10.-board.eye.z)/min(ray.z,-.05);
    let qc = board.eye.xy+ray.xy*clamp(t,0.,1.2);
    var s = p_seen;
    if on_edge {
        let drift = .15*raw_swell(p3.xy*.028+3.).x;
        s = p_seen+drift*p_seen*(1.-p_seen);
    }
    let rem = 1.-smoothstep(.24,.76,s);
    let front = smoothstep(.10,.44,s)*(1.-smoothstep(.44,.74,s));
    if rem <= .001 && front <= .001 { return col_in; }
    let sun2 = normalize(board.sun.xy);
    let m = mist_billow(qc,sun2,3);
    let valley = 1.-.42*smoothstep(3.,14.,p3.z);
    let billow = smoothstep(.24,.76,m.x);
    let front_puff = smoothstep(.26,.68,m.x)*front;
    let lit_c = clamp(.60-.95*m.y+.22*billow,0.,1.);
    // Over bright snow, cool the mist troughs slightly so the rolling fog stays visible against white ground.
    let pale = smoothstep(.74,.88,dot(col_in,vec3(.3,.59,.11)));
    let trough = mix(vec3(.78,.81,.85),vec3(.65,.71,.79),pale);
    let fcol = mix(trough,vec3(.98,.975,.95),lit_c);
    let col = col_in*(1.-.14*front_puff*(1.-smoothstep(.40,.58,s)));
    let alpha = clamp((.20+.27*billow)*rem*valley+.26*front_puff,0.,.72)*(1.-board.empire.z);
    return mix(col,fcol,alpha);
}
// Lighter valley mist for remembered trees, towns, works and outcrops. Uses `foot` to check the model's own hex (counting
// unknown land so a publicly visible wonder on unexplored terrain never picks up a neighbour's fog) and only 2 octaves.
fn valley_fog_model(col_in: vec3f, p3: vec3f, foot: vec2f) -> vec3f {
    if board.empire.z >= 1. || (hex_at(cell_of(foot)).x&3u) != 1u { return col_in; }
    let sun2 = normalize(board.sun.xy);
    let m = mist_billow(p3.xy,sun2,2);
    let valley = 1.-.42*smoothstep(3.,14.,p3.z);
    let billow = smoothstep(.24,.76,m.x);
    let lit_c = clamp(.60-.95*m.y+.22*billow,0.,1.);
    let pale = smoothstep(.74,.88,dot(col_in,vec3(.3,.59,.11)));
    let trough = mix(vec3(.78,.81,.85),vec3(.65,.71,.79),pale);
    let fcol = mix(trough,vec3(.98,.975,.95),lit_c);
    let alpha = clamp((.20+.27*billow)*valley,0.,.62)*(1.-board.empire.z);
    return mix(col_in,fcol,alpha);
}

// The same on the plain plot of a wonder on unknown land, `at` from its middle. It ends in fog all round.
fn fog_on_plot(at: vec3f, p: vec2f) -> f32 {
    let far = max(abs(at.x),max(abs(dot(at.xy,vec2(.5,.8660254))),abs(dot(at.xy,vec2(.5,-.8660254)))));
    let deep = 31.176915-far;
    // What is built on it stands out of the fog.
    return (1.-smoothstep(0.,13.+12.*raw_swell(p*.055).x,deep))*(1.-smoothstep(.3,2.,at.z));
}

// The page's own marks over the lit ground, in the page's own colours.
fn marks_at(p: vec2f) -> vec4f {
    if board.marks.z == 0. { return vec4(0.); }
    let uv = (p-board.marks.xy)/board.marks.zw;
    let m = textureSample(marks,clamped,uv);
    return select(m,vec4(0.),any(uv < vec2(0.)) || any(uv > vec2(1.)));
}

// The Empire map: plain paper with a breath of the land's own paint in it, pale water, and the countries in their colours.
// `paint` is the stored paint of the place and `mark` the page's marks over it. A country's thin tint on the painted land
// becomes its colour here, and its border stays the line it is.
// The look it shares with the flat 2D map, from `mapLook.json` (a test compares them): the paper, a sea between its coast and its ocean,
// the pen along the coast, and how much of a country's colour lies on land and on sea.
const PAPER = vec3f(.937,.902,.816);
const PAPER_SEA = vec3f(.673,.778,.798);
const PAPER_PEN = vec3f(.373,.455,.447);
const PAPER_WASH = vec2f(.30,.18);
fn paper_at(paint: vec4f, mark: vec4f) -> vec3f {
    let water = smoothstep(.25,.75,paint.a);
    let grey = dot(paint.rgb,vec3(.3,.59,.11));
    let land = PAPER+.20*(mix(vec3(grey),paint.rgb,.8)-vec3(.52,.50,.38));
    let base = mix(land,PAPER_SEA+.05*(grey-.4),water);
    let thin = 1.-smoothstep(.5,.85,mark.a);
    let full = mix(PAPER_WASH.x,PAPER_WASH.y,water)*smoothstep(0.,mix(.12,.063,water),mark.a);
    let strong = max(mark.a,full*thin);
    return mark.rgb*(strong/max(mark.a,.001))+base*(1.-strong);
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
