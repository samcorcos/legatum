// The board's seas and shores, after ground.wgsl. What stays the same is painted with the ground (`beached`, `sea_at`). The
// surf is worked out in every frame (`surf_at`), from the stored shores alone: a place in a known hex reads no more than
// one texel past it.

// How long a wave is from one crest to the next, in map units.
const WAVES = 7.5;
// How often one comes in, each second.
const OFTEN = .105;

fn pigment(r: f32, g: f32, b: f32) -> vec3f { return pow(vec3(r,g,b)/255.,vec3(2.2)); }
// The way the shore runs at a place, turned to the side the wind blows to. The shore's own texels reach two units on, into
// land the seat may not know, so it looks no further than this.
fn along_shore(p: vec2f) -> vec2f {
    let away = vec2(shore_at(p+vec2(1.,0.)).inland,shore_at(p+vec2(0.,1.)).inland)
        -vec2(shore_at(p-vec2(1.,0.)).inland,shore_at(p-vec2(0.,1.)).inland);
    let way = vec2(-away.y,away.x)/max(length(away),.14);
    return way*select(-1.,1.,dot(way,vec2(.966,-.259)) >= 0.);
}
// The beach: dry sand out of the grass, wide in one bay and narrow in the next, then wet sand down to the water. Hills and
// mountains meet the sea in dark shingle and boulders.
fn beached(ground: vec3f, p: vec2f, here: Shore, clear: f32, scale: f32) -> vec3f {
    if here.inland > 13. || clear <= 0. { return ground; }
    let land = grounds_at(p,scale);
    // Low land has rocky stretches too. The sand narrows into them slowly, or it would end as if cut off.
    let rocky = smoothstep(.08,.34,grain(p.yx+vec2(3.,151.),.011,scale)+.08*grain(p,.06,scale))*(1.-land.biome.z);
    let high = smoothstep(.3,.6,land.hills+land.peaks);
    let crag = max(high,rocky);
    let mid = grain(p,.21,scale);
    let fine = grain(p,.8,scale);
    let stroke = brushed_on(p,normalize(along_shore(p)+vec2(.02,0.)),vec2(5.,.7),.16,67u,scale);
    // Broad sand lies in some bays, and elsewhere the grass comes almost to the water.
    let wide = mix(max(5.6+19.*grain(p+vec2(40.,9.),.013,scale),1.5),1.6,crag);
    let far = here.inland+2.2*mid+1.1*fine+.7*stroke.shade*stroke.cover;
    // As far as the wash runs up (`surf_at`), low land is sand or shingle, or waves would break over grass and fields. One texel
    // more, for a page mixes neighbours.
    let washed_ = (1.-smoothstep(3.6,4.7,here.inland-.9*max(mid,0.)-1./scale))*(1.-high);
    let cover = max(1.-smoothstep(wide-1.,wide+.8,far),washed_)*clear;
    let b = land.biome;
    var sand = pigment(208.,194.,152.)*b.x+pigment(204.,193.,154.)*b.y+pigment(222.,203.,158.)*b.z+pigment(172.,172.,162.)*b.w;
    sand *= 1.+.22*grain(p,.09,scale)+.14*fine+.13*stroke.shade*stroke.cover+.1*stroke.light;
    sand = mix(sand,pigment(128.,121.,108.)*(1.+.5*mid+.4*fine),crag);
    let stone = stones(p*.42,scale/.42);
    sand = mix(sand,mix(pigment(92.,88.,82.),pigment(158.,152.,140.),stone.z)*(1.+.5*stone.y),stone.x*crag);
    // The tide leaves a thin dark line of weed, and wet sand below it.
    let weed = (1.-smoothstep(.15,.6+.5/scale,abs(here.inland-2.7-.9*mid)))*smoothstep(-.05,.2,fine+mid)*(1.-crag);
    sand *= 1.-.3*weed;
    let wet = 1.-smoothstep(1.,2.1,here.inland+.8*mid);
    sand *= mix(vec3(1.),vec3(.52,.55,.58),wet);
    // The grass thins and pales before the sand begins.
    let edge = (1.-smoothstep(wide,wide+3.,far))*clear;
    return mix(mix(ground,ground*vec3(1.12,1.06,.86),.6*edge),sand,cover);
}
// The sea: sand that shows through at the edge, clear green water over it, the shelf, then the deep.
fn sea_at(p: vec2f, here: Shore, scale: f32) -> vec3f {
    let large = grain(p,.065,scale);
    let mid = grain(p.yx+vec2(13.,9.),.26,scale);
    let far = grain(p+vec2(17.,53.),.011,scale);
    let broad = grain(p.yx+vec2(5.,91.),.027,scale);
    let land = grounds_at(p,scale);
    let crag = smoothstep(.3,.6,land.hills+land.peaks);
    // The swell runs one way over the open sea and turns in along the shore.
    let wind = vec2(.966,-.259);
    let way = normalize(wind+vec2(.259,.966)*1.3*broad+1.8*along_shore(p)*smoothstep(-15.,-6.,here.inland));
    let long = brushed_on(p*.3,way,vec2(5.8,.8),.12,53u,scale/.3);
    let short = brushed_on(p*.8,way,vec2(4.6,.62),.2,59u,scale/.8);
    let out = -here.inland+2.4*large+1.1*mid+.5*short.shade;
    let shelf = smoothstep(.10,.80,here.shallow+.12*far+.10*broad+.04*long.shade);
    // Over the shelf the bottom falls away from the shore, so a pond of one hex is dark in the middle too.
    let floor = mix(pigment(134.,174.,169.),pigment(118.,159.,161.),smoothstep(6.,15.5,out));
    // The deep is one cold blue. It only pales a little here and there: patches of it would look like the shadows of clouds.
    let open_ = pigment(79.,112.,131.)*(1.+.16*far+.12*broad);
    var water = mix(open_,floor,shelf);
    // Weed and rock on the bottom, seen through the shallows.
    let q = vec2(.8*p.x-.6*p.y,.6*p.x+.8*p.y)+26.*vec2(grain(p,.037,scale),grain(p.yx+vec2(43.,7.),.041,scale));
    let weed = smoothstep(.02,.3,grain(q+vec2(71.,23.),.05,scale)+.35*mid+.25*large);
    water = mix(water,pigment(104.,146.,141.),.5*weed*shelf*smoothstep(4.,9.,out));
    water = mix(water,pigment(156.,194.,179.),(1.-smoothstep(3.,12.,out))*mix(.9,.5,crag));
    water = mix(water,pigment(188.,203.,172.),(1.-smoothstep(.2,4.4,out))*mix(.8,.15,crag));
    water *= 1.+.16*broad+.10*min(long.cover,1.)*long.shade+.05*min(short.cover,1.)*short.shade+.3*(long.light+.5*short.light);
    return water;
}
// ---- in every frame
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
