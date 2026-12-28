// The fire in the hearth of a Barbarian Camp in sight, after light.wgsl. models.wgsl reads it too, for the light on the camp.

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

struct Campfire {
    @builtin(position) clip: vec4f,
    // From the middle of the glow, or from the foot of the flames, both 1 at their ends.
    @location(0) at: vec2f,
    // What tells it from the next, how much of it shows, and 1 for the flames.
    @location(1) @interpolate(flat) own: vec3f,
}
// `place` is the camp's middle and how it is turned. First the glow on the ground, then the flames, which face the eye.
@vertex fn campfire(@builtin(vertex_index) i: u32, @location(0) place: vec4f, @location(1) shown: f32) -> Campfire {
    let k = i%6u;
    let corner = vec2(f32(k == 1u || k == 2u || k == 4u),f32(k == 2u || k == 4u || k == 5u));
    let foot = place.xyz+vec3(hearth(place.w),.3);
    let own = vec3(camp_luck(place.xy),shown,f32(i/6u));
    if i < 6u {
        let at = corner*2.-1.;
        return Campfire(board.view*vec4(foot+vec3(at*GLOW,0.),1.),at,own);
    }
    let across = normalize(transpose(board.view)[0].xyz);
    // They stand up, and lean back a little from a high eye, or nothing would show from straight above.
    let up = normalize(vec3(0.,0.,1.)+.8*normalize(transpose(board.view)[1].xyz));
    let at = vec2(corner.x*2.-1.,corner.y);
    return Campfire(board.view*vec4(foot+across*at.x*FLAMES.x*.5+up*at.y*FLAMES.y,1.),at,own);
}

// The colour is already multiplied by how much it covers. The glow covers nothing and only adds its light.
@fragment fn campfire_color(v: Campfire) -> @location(0) vec4f {
    let pixel = max(fwidth(v.at.x),fwidth(v.at.y));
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
