// Camp hearths and burning roofs in sight, after light.wgsl. models.wgsl reads it too, for the light on the camp.

// Where the hearth lies from the middle of a camp that faces north, and how far its light goes over the ground: never past
// the camp's own hex (campfire.rs).
const HEARTH = 22.;
const GLOW = 11.5;
// How wide and how high the flames may go.
const FLAMES = vec2f(5.2,6.4);

fn hearth(turn: f32) -> vec2f { return HEARTH*vec2(-sin(turn),cos(turn)); }
// What tells one camp's fire from the next.
fn camp_luck(middle: vec2f) -> f32 { return fract(sin(dot(floor(middle),vec2(12.9898,78.233)))*43758.547)*6.2831853; }
// How strongly the fire burns now, about 1. Slow enough for eight pictures a second.
fn flicker(luck: f32) -> f32 {
    let t = board.seconds;
    return 1.+.13*sin(1.9*t+luck)+.09*sin(3.7*t+2.3*luck)+.05*sin(5.3*t+3.1*luck);
}
// The warm light of the fire on what stands in the camp, `at` from its middle.
fn camp_light(at: vec3f, n: vec3f, paint: vec3f, turn: f32, luck: f32) -> vec3f {
    let to = vec3(hearth(turn),2.5)-at;
    let far = length(to);
    let light = max(dot(n,to)/far+.2,0.)*(1.-smoothstep(1.,42.,far));
    return light*flicker(luck)*mix(.8,.3,max(n.z,0.))*(paint+.03)*vec3(1.,.46,.15);
}

fn speck(p: vec2f) -> f32 {
    let i = floor(p);
    let f = p-i;
    let s = f*f*(3.-2.*f);
    let a = mix(chance(i),chance(i+vec2(1.,0.)),s.x);
    return mix(a,mix(chance(i+vec2(0.,1.)),chance(i+vec2(1.,1.)),s.x),s.y);
}
fn chance(p: vec2f) -> f32 { return fract(sin(dot(p,vec2(12.9898,78.233)))*43758.547); }

struct Campfire {
    @builtin(position) clip: vec4f,
    // From the middle of the glow, or from the foot of the flames, both 1 at their ends.
    @location(0) at: vec2f,
    // Seed, visibility, second quad, and kind (camp, smoke, burning roof).
    @location(1) @interpolate(flat) own: vec4f,
}
// `place` is the camp's middle and how it is turned. First the glow on the ground, then the flames, which face the eye.
@vertex fn campfire(@builtin(vertex_index) i: u32, @location(0) place: vec4f, @location(1) style: vec2f) -> Campfire {
    let k = i%6u;
    let corner = vec2(f32(k == 1u || k == 2u || k == 4u),f32(k == 2u || k == 4u || k == 5u));
    let foot = place.xyz+vec3(hearth(place.w),.3);
    let own = vec4(camp_luck(place.xy),style.x,f32(i/6u),style.y);
    let across = normalize(transpose(board.view)[0].xyz);
    let at = vec2(corner.x*2.-1.,corner.y);
    if style.y > .5 {
        // Smoke first, then the fire. Both lie in the plane through the roof facing the eye.
        // Keep its depth all the way up the column, so the smoke cannot climb over a nearer figure.
        let up = normalize(transpose(board.view)[1].xyz);
        let smoke = i < 6u;
        let width = select(6.,14.,smoke);
        let height = select(select(0.,10.+1.8*sin(own.x),style.y > 1.5),39.,smoke);
        let drift = select(0.,12.,smoke)*at.y*dot(across.xy,vec2(.966,-.259));
        let p = place.xyz+across*(at.x*width+drift)+up*(at.y*height-1.);
        return Campfire(board.view*vec4(p,1.),at,own);
    }
    if i < 6u {
        let ground = corner*2.-1.;
        return Campfire(board.view*vec4(foot+vec3(ground*GLOW,0.),1.),ground,own);
    }
    // They stand up, and lean back a little from a high eye, or nothing would show from straight above.
    let up = normalize(vec3(0.,0.,1.)+.8*normalize(transpose(board.view)[1].xyz));
    return Campfire(board.view*vec4(foot+across*at.x*FLAMES.x*.5+up*at.y*FLAMES.y,1.),at,own);
}

// Two scales of noise travel up through a widening column of soot and a narrowing bed of flame.
fn roof_color(v: Campfire, pixel: f32) -> vec4f {
    let x = v.at.x;
    let h = v.at.y;
    let smoke = v.own.z < .5;
    let t = board.seconds*select(1.7,.7,smoke);
    let p = v.at*select(vec2(3.6,2.3),vec2(2.6,4.2),smoke)+vec2(v.own.x,-t);
    let roll = speck(p);
    let grain = speck(p*2.35+vec2(4.,.45*t));
    let eddy = .66*roll+.34*grain-.5;
    if smoke {
        let wide = .18+.67*h;
        let edge = abs(x-.45*eddy)/wide;
        let thick = (1.-smoothstep(.05,1.,edge-eddy))*(1.-smoothstep(.12,1.,h));
        let alpha = thick*smoothstep(0.,.11,h)*(.66+.48*eddy);
        let ash = select(vec3(.13,.11,.09),vec3(.043,.032,.024),v.own.w > 1.5);
        return vec4(ash*(1.+eddy)*alpha,alpha);
    }
    // The base rolls along the ridge. Torn tips curl downwind and lose colour into the smoke.
    let curl = sin(8.*h-1.6*t+v.own.x);
    let spread = abs(x-h*(.18*curl+.16*h+.48*eddy));
    let heat = .73-spread-.96*h+eddy*(.68+1.25*h);
    let soft = .13+.65*pixel;
    let foot = smoothstep(0.,.19,h+.09*eddy-.12*spread);
    let alpha = foot*smoothstep(-soft,soft,heat)*(.94-.48*h)*(1.-smoothstep(.68,1.,h));
    let core = smoothstep(-.05,.58,heat-.12*h);
    let flame = mix(vec3(.79,.24,.055),vec3(1.,.86,.42),core);
    let glow = max(0.,1.-length(vec2(x,1.9*h)));
    return vec4(flame*alpha+vec3(.39,.15,.025)*glow*glow*foot,alpha);
}

// The colour is already multiplied by how much it covers. The glow covers nothing and only adds its light.
@fragment fn campfire_color(v: Campfire) -> @location(0) vec4f { return (1.-board.empire.y)*fire_color(v); }
fn fire_color(v: Campfire) -> vec4f {
    let pixel = max(fwidth(v.at.x),fwidth(v.at.y));
    if v.own.w > .5 { return roof_color(v,pixel); }
    let luck = v.own.x;
    if v.own.z < .5 {
        let near = max(1.-length(v.at),0.);
        return vec4(vec3(.42,.19,.055)*near*near*flicker(luck)*v.own.y,0.);
    }
    let t = board.seconds;
    var cover = 0.;
    var heat = 0.;
    // Three tongues, the middle one the tallest. Each rises and falls and sways by itself.
    for (var i = 0; i < 3; i++) {
        let k = f32(i)-1.;
        let own = luck+2.1*k;
        let high = (.86-.3*abs(k)+.05*k)*(1.+.10*sin((2.3+.6*k)*t+own)+.05*sin((4.7+k)*t+2.*own));
        let up = v.at.y/high;
        if up >= 1. { continue; }
        let sway = .22*up*up*sin(1.6*t+own-2.*up);
        let half = .46*pow(up+.03,.3)*(1.-up);
        let inside = half-abs(v.at.x-.42*k*(1.-.45*up)-sway);
        let soft = max(.07,.7*pixel);
        cover = max(cover,smoothstep(-soft,soft,inside));
        heat = max(heat,clamp(inside/.34,0.,1.)*(1.-.55*up));
    }
    let color = mix(mix(vec3(.72,.23,.06),vec3(.94,.55,.17),smoothstep(0.,.4,heat)),vec3(.98,.84,.52),smoothstep(.45,.9,heat));
    let shown = .95*cover*v.own.y;
    return vec4(color*shown,shown);
}
