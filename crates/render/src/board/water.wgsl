// The board's seas and shores. The ground pages hold the beach, sea bed and broken foam.
// On sand the surf runs up and back at the same pace as the boats.
const WAVES = 7.5;
// How often one comes in, each second.
const OFTEN = .105;

fn pigment(r: f32, g: f32, b: f32) -> vec3f { return pow(vec3(r,g,b)/255.,vec3(2.2)); }
// The way the shore runs at a place, turned to the side the wind blows to. The shore's own texels reach two units on, into
// land the seat may not know, so it looks no further than this.
struct Coast { along: vec2f, point: f32 }
fn coast_at(p: vec2f, inland: f32) -> Coast {
    let a = vec2(shore_at(p+vec2(1.,0.)).inland,shore_at(p+vec2(0.,1.)).inland);
    let b = vec2(shore_at(p-vec2(1.,0.)).inland,shore_at(p-vec2(0.,1.)).inland);
    let away = a-b;
    let way = vec2(-away.y,away.x)/max(length(away),.14);
    // On a point the ground to either side falls seaward. In a bay it rises.
    let bend = 4.*inland-dot(a+b,vec2(1.));
    return Coast(way*select(-1.,1.,dot(way,vec2(.966,-.259)) >= 0.),smoothstep(-.16,.16,bend));
}
// The beach: dry sand out of the grass, wide in one bay and narrow in the next, then wet sand down to the water. Hills and
// mountains meet the sea in dark shingle and low cliffs.
fn beached(ground: vec3f, p: vec2f, here: Shore, clear: f32, ice: f32, scale: f32) -> vec3f {
    if here.inland >= 15.75 || clear <= 0. { return ground; }
    let land = grounds_at(p,scale);
    let coast = coast_at(p,here.inland);
    let crag = smoothstep(.16,.64,land.hills+land.peaks);
    let mid = grain(p,.21,scale);
    let fine = grain(p,.8,scale);
    let stroke = brushed_on(p,normalize(coast.along+vec2(.02,0.)),vec2(5.,.7),.16,67u,scale);
    let brush = stroke.shade*stroke.cover;
    // Broad sand lies in some bays, and elsewhere the grass comes almost to the water.
    // Use the same reach as Land::off_sand, independent of nearby farms.
    let rocky = smoothstep(.08,.34,grain(p.yx+vec2(3.,151.),.011,scale)+.08*grain(p,.06,scale))*(1.-land.biome.z);
    let reach = max(5.6+19.*grain(p+vec2(40.,9.),.013,scale),1.5);
    let beach = mix(reach,1.6,rocky);
    let wide = mix(mix(beach,3.8+3.*mid,crag),4.6+.15*beach+2.*mid,ice);
    let far = here.inland+2.2*mid+1.1*fine+.7*brush;
    let fade = clear*(1.-smoothstep(14.,15.75,here.inland));
    // Leave sand under the whole wash and one extra page texel for filtering.
    let washed_ = (1.-smoothstep(3.6,4.7,here.inland-.9*max(mid,0.)-1./scale))*(1.-max(crag,ice));
    let cover = max(washed_,1.-smoothstep(wide-1.,wide+1.,far))*fade;
    let b = land.biome;
    var sand = pigment(208.,194.,152.)*b.x+pigment(204.,193.,154.)*b.y+pigment(222.,203.,158.)*b.z+pigment(200.,216.,220.)*b.w;
    sand *= 1.+.22*grain(p,.09,scale)+.14*fine+.13*brush+.1*stroke.light;
    sand = mix(sand,pigment(128.,121.,108.)*(1.+.5*mid+.4*fine),crag);
    let stone = stones(p*.42,scale/.42);
    sand = mix(sand,mix(pigment(92.,88.,82.),pigment(158.,152.,140.),stone.z)*(1.+.5*stone.y),stone.x*crag);
    // The tide leaves a thin dark line of weed, and wet sand below it.
    let weed = (1.-smoothstep(.15,.6+.5/scale,abs(here.inland-2.7-.9*mid)))*smoothstep(-.05,.2,fine+mid)*(1.-crag);
    sand *= 1.-.3*weed;
    let wet = 1.-smoothstep(1.,2.1,here.inland+.8*mid);
    sand *= mix(vec3(1.),vec3(.52,.55,.58),wet);
    if ice > 0. {
        // Sculpted glacial shelf: cool wind-drifted snow ridges, stepped blue-grey ice face,
        // scattered frosted ice hummocks (reusing `stone`), and jagged stress fractures across the shelf.
        let slab = grain(p+vec2(40.,9.),.09,scale);
        let face = 1.-smoothstep(.15,1.25,here.inland+1.4*(mid-slab)+.5*fine);
        let ridge = smoothstep(-.3,.3,slab+.6*mid+.35*brush);
        // Roughened fractures broken up by grain across the shelf width without smooth closed loops.
        let split = (1.-smoothstep(.01,.03+.02/scale,abs(slab+.35*mid+.3*fine)))*smoothstep(0.,.25,mid+.5*fine);
        // Keep shadowed drift troughs cool blue-grey and crests crisp white below clip.
        var frost = mix(vec3(.62,.75,.85),vec3(.9,.93,.95),ridge)*(1.+.2*mid+.14*fine+.2*stone.x*stone.y);
        frost = mix(frost,vec3(.34,.5,.62),max(face,.62*split));
        sand = mix(sand,frost,ice);
    }
    // The grass thins and pales before the sand begins.
    let edge = (1.-smoothstep(wide,wide+2.,far))*fade*(1.-ice);
    return mix(mix(ground,ground*vec3(1.12,1.06,.86),.6*edge),sand,cover);
}
// On a long spit the bent biome lookup can miss the land entirely and
// default to plains. Use the same unbent bank for the ice and the shallows.
// Three rows cover the two banks of a bay even beside a water hex centre.
fn frozen_bank(p: vec2f) -> f32 {
    let row = i32(round(p.y/DOWN));
    var cold = 0.;
    var all_ = 0.;
    for (var r = row-1; r <= row+1; r++) {
        let col = i32(round(p.x/ACROSS-.5*f32(r&1)));
        for (var c = col-1; c <= col+1; c++) {
            let t = vec2(c,r);
            let h = hex_at(t);
            if (h.x&3u) == 0u || (h.y&255u) > 3u { continue; }
            let off = p-middle(t);
            let w = exp(-.0008*dot(off,off));
            all_ += w;
            if (h.y&255u) == 3u { cold += w; }
        }
    }
    return smoothstep(.2,.8,cold/max(all_,1e-6))*smoothstep(.001,.01,all_);
}
struct Bank { crag: f32, ice: f32, sand: f32 }
fn bank_at(p: vec2f) -> Bank {
    // A ground's share on land is relative to the other grounds. At sea
    // the last sliver can therefore count as a whole hill, then disappear.
    // Fade each known neighbour to zero before it leaves the four samples.
    var crag = 0.;
    var ice = 0.;
    var sand = 0.;
    let row = i32(floor(p.y/DOWN));
    for (var r = row; r <= row+1; r++) {
        let col = i32(floor(p.x/ACROSS-.5*f32(r&1)));
        for (var c = col; c <= col+1; c++) {
            let t = vec2(c,r);
            let hex = hex_at(t);
            if (hex.x&3u) == 0u || (hex.y&255u) > 3u { continue; }
            let weight = 1.-smoothstep(31.,53.,distance(p,middle(t)));
            let high = (hex.z&3u) == HILLS || (hex.z&3u) == PEAKS;
            let cold = (hex.y&255u) == 3u;
            if high { crag = max(crag,weight); }
            if cold { ice = max(ice,weight); }
            if !high && !cold { sand = max(sand,weight); }
        }
    }
    return Bank(crag,ice,sand);
}
// The sea bed and the broken foam at the foot of a cliff.
fn sea_at(p: vec2f, here: Shore, frost: f32, scale: f32) -> vec3f {
    let large = grain(p,.065,scale);
    let mid = grain(p.yx+vec2(13.,9.),.26,scale);
    let far = grain(p+vec2(17.,53.),.011,scale);
    let broad = grain(p.yx+vec2(5.,91.),.027,scale);
    var bank: Bank;
    if here.inland > -15.9 { bank = bank_at(p); }
    let ice = max(frost,bank.ice);
    let crag = bank.crag;
    let coast = coast_at(p,here.inland);
    // The swell runs one way over the open sea and turns in along the shore.
    let wind = vec2(.966,-.259);
    let way = normalize(wind+vec2(.259,.966)*1.3*broad+1.8*coast.along*smoothstep(-15.,-6.,here.inland));
    let long = brushed_on(p*.3,way,vec2(5.8,.8),.12,53u,scale/.3);
    let short = brushed_on(p*.8,way,vec2(4.6,.62),.2,59u,scale/.8);
    let out = -here.inland+2.4*large+1.1*mid+.5*short.shade;
    let shelf = smoothstep(.10,.80,here.shallow+.12*far+.10*broad+.04*long.shade);
    // Over the shelf the bottom falls away from the shore, so a pond of one hex is dark in the middle too.
    let floor = mix(pigment(147.,189.,178.),pigment(126.,168.,168.),smoothstep(3.,15.5,out-11.*broad));
    // The deep is one cold blue. It only pales a little here and there: patches of it would look like the shadows of clouds.
    let open_ = pigment(79.,112.,131.)*(1.+.16*far+.12*broad);
    var water = mix(open_,floor,shelf);
    // Weed and rock on the bottom, seen through the shallows.
    let q = vec2(.8*p.x-.6*p.y,.6*p.x+.8*p.y)+26.*vec2(grain(p,.037,scale),grain(p.yx+vec2(43.,7.),.041,scale));
    let weed = smoothstep(.19,.42,grain(q+vec2(71.,23.),.09,scale)+.25*mid+.15*large);
    water = mix(water,pigment(110.,151.,150.),.42*weed*shelf*smoothstep(3.,9.,out));
    if here.inland > -15.9 {
        let reach = smoothstep(-15.9,-11.,here.inland);
        let edge = pigment(166.,199.,175.);
        let pool = mix(edge,pigment(119.,172.,184.),ice);
        let depth = out-14.*broad;
        water = mix(water,pool,(1.-smoothstep(.2,11.,depth))*reach);
        let melt = 1.-smoothstep(3.,15.8,out-2.*broad);
        water = mix(water,pigment(89.,145.,166.),.69*ice*melt*reach);
        // Sand under the water shows through in patches between deeper channels.
        let bar = (1.-smoothstep(.4,2.9,abs(depth-8.)))*smoothstep(-.16,.14,large+.3*mid);
        water = mix(water,pigment(172.,203.,175.),.5*bar*reach*(1.-ice));
        let fine = grain(p,.68,scale);
        let wash = -here.inland+1.8*mid+.95*fine;
        // A breaker leaves gaps longer than the crest. Away from the rocks only
        // exposed stretches get a second breaker.
        let exposed = clamp(.45*coast.point+.55*crag+1.1*broad,0.,1.);
        let gaps = smoothstep(.13,.33,large+.22*mid+.14*fine+.27*(exposed-.45));
        let lip = 1.-smoothstep(.22,1.05+.35/scale,abs(wash-2.2-1.4*large));
        let crest = 1.-smoothstep(.16,.88+.35/scale,abs(wash-5.3-5.*large-3.*broad));
        let open = select(1.,smoothstep(1.,5.,from_river(here,half_river(here))),here.half_width > 0.);
        let foam = max(lip,.74*crest*exposed)*gaps*open*crag;
        water = mix(water,pigment(233.,242.,233.),.82*foam);
    }
    water *= 1.+.16*broad+.10*min(long.cover,1.)*long.shade+.05*min(short.cover,1.)*short.shade+.3*(long.light+.5*short.light);
    return water;
}
// The surf at a place: how much foam lies there, how far the wash covers the sand, and the light on the swell that brings
// it. Where `seconds` stands still each stretch of shore stays at its own moment, so a still map shows all of them.
fn surf_at(p: vec2f, here: Shore, seconds: f32, zoom: f32) -> vec3f {
    let pixel = 1./zoom;
    let mid = grain(p,.16,zoom);
    let fine = grain(p,.62,zoom);
    let d = here.inland+1.3*mid+.6*fine;
    let t = seconds*OFTEN+2.6*grain(p,.012,zoom)+.7*grain(p,.041,zoom);
    // A breaker comes in, foam trailing behind it, and falls apart along its length.
    let v = fract(d/WAVES-t);
    let near = smoothstep(-13.,-5.5,d)*(1.-smoothstep(-2.6,-.6,d));
    let whole = smoothstep(-.02,.2,grain(p+vec2(.35,.2)*seconds,.06,zoom)+.25*fine);
    let crest = (1.-smoothstep(.5,.54+.1*pixel,v))*smoothstep(.36-.1*pixel,.5,v);
    let trail = (1.-smoothstep(.45,.5,v))*smoothstep(.1,.45,v)*smoothstep(.02,.24,fine+.5*mid);
    // Then it runs up the sand and slides back, with a lip of foam that thins as it goes.
    let turn = sin(6.2831853*(t-.32));
    let edge = .1+1.5*turn;
    let lip = 1.-smoothstep(.2,.75+.6*pixel,abs(d-edge));
    let lace = (1.-smoothstep(0.,3.6,edge-d))*step(d,edge)*smoothstep(.0,.2,fine+.35*mid);
    let foam = max(near*whole*(crest+.45*trail),max(lip*(.75+.25*turn),.6*lace));
    let film = 1.-smoothstep(-.2-.5*pixel,.2+.5*pixel,d-edge);
    let swell = sin(6.2831853*(v-.32))*smoothstep(-15.5,-8.,d)*(1.-smoothstep(-3.,-1.,d));
    return vec3(clamp(foam,0.,1.),film,swell);
}

// ---- rivers
// Which way a river runs here. The page says so in the river's own texels, clear of the sea, where the third number is a
// bearing and not a depth. Each texel has to pass the test it was written by (`DRY` in shoreField.ts), or a depth is taken for
// a way. Ways are mixed and not the numbers, which start again at the east. Nothing where no texel tells a way.
fn run_at(p: vec2f) -> vec2f {
    let last = vec2i(textureDimensions(shore))-1;
    let at = (p+vec2(31.176915,36.))/2.-.5;
    let first = vec2i(floor(at));
    let t = fract(at);
    var way = vec2f(0.);
    for (var k = 0; k < 4; k++) {
        let o = vec2i(k&1,k>>1);
        let s = textureLoad(shore,clamp(first+o,vec2i(0),last),0);
        let share = mix(1.-t,t,vec2f(o));
        let told = s.w > 0. && s.x*255. > 151.5 && s.y*255. > 80.5;
        let a = s.z*255.*.024543693;
        way += share.x*share.y*f32(told)*vec2(cos(a),sin(a));
    }
    return way/max(length(way),1e-3);
}
// Long streaks that slide downstream, from about -.3 to .3. Two sets take turns, each fading out before it has gone far, so
// that a bend never tears them.
fn stream(p: vec2f, run: vec2f, seconds: f32, zoom: f32) -> f32 {
    var out = 0.;
    for (var k = 0; k < 2; k++) {
        let own = f32(k);
        let f = fract(seconds*.42+.5*own+grain(p,.021,zoom));
        let q = p-run*(f-.5)*5.+own*vec2(37.3,11.9);
        var streak = 0.;
        for (var s = -3; s <= 3; s++) { streak += grain(q+run*f32(s)*.95,.95,zoom); }
        out += streak*.143*(1.-abs(2.*f-1.));
    }
    return out;
}
