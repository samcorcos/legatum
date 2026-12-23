// Coordinates are map pixels (east, south, elevation). The ground uses the
// existing camera matrix exactly. Only relief moves toward the top of the map.
struct Globals {
    camera: mat4x4f,
    bounds: vec4f,
    // Seconds on the host's motion clock, pixels per map pixel, shadow texel.
    frame: vec4f,
}
@group(0) @binding(0) var<uniform> g: Globals;
@group(0) @binding(1) var shadows: texture_depth_2d;
@group(0) @binding(2) var pcf: sampler_comparison;

@group(1) @binding(0) var fog: texture_2d<f32>;

struct Vertex {
    @location(0) p: vec3f,
    @location(1) normal: vec3f,
    @location(2) color: vec3f,
    @location(3) water: f32,
    @location(4) owner: vec2u,
}
struct Surface {
    @builtin(position) clip: vec4f,
    @location(0) p: vec3f,
    @location(1) normal: vec3f,
    @location(2) color: vec3f,
    @location(3) water: f32,
    @location(4) visibility: f32,
}
const SUN = vec3f(-1.08, -.48, 1.);

fn light_uv(p: vec3f) -> vec2f {
    return (p.xy - SUN.xy * p.z - g.bounds.xy) * g.bounds.zw;
}

@vertex fn sunlight(v: Vertex) -> @builtin(position) vec4f {
    let uv = light_uv(v.p);
    return vec4(uv * vec2(2., -2.) + vec2(-1., 1.), .5 - v.p.z / 128., 1.);
}

@vertex fn project(v: Vertex) -> Surface {
    let ground = v.p.xy - vec2(0., .65 * v.p.z);
    let clip = g.camera * vec4(ground, .5 - v.p.z / 128., 1.);
    // Keep the owning hex even when a canopy overhangs its neighbour.
    let visibility = .5 + .5 * textureLoad(fog, v.owner, 0).r;
    return Surface(clip, v.p, v.normal, v.color, v.water, visibility);
}

fn sunlight_at(p: vec3f) -> f32 {
    let uv = light_uv(p);
    let z = .5 - (p.z + .105) / 128.;
    let d = vec2(g.frame.z * .39);
    return .25 * (textureSampleCompareLevel(shadows, pcf, uv + d, z)
                + textureSampleCompareLevel(shadows, pcf, uv - d, z)
                + textureSampleCompareLevel(shadows, pcf, uv + vec2(d.x, -d.y), z)
                + textureSampleCompareLevel(shadows, pcf, uv + vec2(-d.x, d.y), z));
}

// Four lattice samples at once. Integer hashing keeps the grain fixed when
// panning, even far from the origin. Fade subpixel detail before aliasing.
fn grain(p: vec2f, frequency: f32) -> f32 {
    let q = p * frequency;
    let ij = vec2u(vec2i(floor(q)));
    let a = vec4u(ij.x) + vec4u(0,1,0,1);
    let b = vec4u(ij.y) + vec4u(0,0,1,1);
    var h = a * 374761393u + b * 668265263u;
    h = (h ^ (h >> vec4u(13))) * 1274126177u;
    let c = vec4f(h ^ (h >> vec4u(16))) / 4294967296. - .5;
    let f = fract(q);
    let t = f*f*(3.-2.*f);
    let n = mix(c.xz, c.yw, t.x);
    return mix(n.x, n.y, t.y) * smoothstep(.58, 1.85, g.frame.y / frequency);
}

fn display(c: vec3f) -> vec3f {
    // Soft shoulder for white rock, snow and sun glints.
    let rgb = c * (.92 + .18 * c) / (1. + .36 * c);
    return select(rgb*12.92, 1.055 * pow(rgb, vec3(.416667)) - .055, rgb > vec3(.0031308));
}

@fragment fn shade(v: Surface) -> @location(0) vec4f {
    let p = v.p.xy;
    let live = smoothstep(.55, .98, v.visibility);
    let large = grain(p, .065);
    let middle = grain(p.yx + vec2(13., 9.), .26);
    let fine = grain(p + vec2(5., 3.), 1.07);
    let detail = grain(p.yx, 2.4);
    // Grassland is quiet enough to carry the map marks. Reduce fine contrast
    // there while keeping stronger texture in the canopies and exposed rock.
    let mottling = large*.24 + middle*.22 + fine*.28 + detail*.21;
    var n = normalize(v.normal);
    var base = v.color * (1. + mottling);
    var reflection = vec3(0.);
    if v.water < 0. {
        base *= 1. + .5*mottling;
    } else {
        let elevation = v.p.z;
        let ridge = smoothstep(4.2, 11., elevation);
        let grass = smoothstep(.01,.09,base.g-base.b) * (1.-smoothstep(.32,.58,base.r));
        base *= mix(vec3(1.),vec3(1.06,1.,.90),grass);
        // Broad shoulder on the hills. On mountains the small near-vertical
        // fissures run across the bedding, and snow settles on flatter ledges.
        if ridge > 0. {
            let bedding = grain(vec2(p.x*.48 + p.y*.35, elevation*2.2 + p.y*.14), .31);
            let fracture = grain(vec2(p.x + p.y*.47 + elevation*.24, p.y*.28), .46);
            let face = 1. - smoothstep(.55, .92, n.z + .12*middle);
            let mountain = smoothstep(13.,22.,elevation);
            let ochre = vec3(.43,.30,.15);
            let stone = mix(ochre,vec3(.285,.241,.191),mountain);
            let split = smoothstep(.20,.46,abs(fracture)+fine*.15);
            let rock = stone * (1. + bedding*.62 + fracture*.36 + mottling - split*.39);
            let snow = smoothstep(20.,26.,elevation + 7.*large + 4.*middle)
                     * smoothstep(.42,.82,n.z + fracture*.33);
            base = mix(base,rock,ridge*max(face*.89,mountain));
            base = mix(base,vec3(.80,.86,.90)*(1.+fine*.19),snow);
            n = normalize(vec3(n.xy*(1.+.37*ridge),n.z));
        }

        // Ocean saturates at 1. Rivers continue to 1.8 at their centerline.
        // Exclude elevated banks from the foam mask even when they interpolate
        // through the same wetness values as the beach.
        let sea = smoothstep(.44, .96, v.water);
        if sea > 0. {
            let t = g.frame.x * live;
            let swell = grain(p*vec2(.68,1.46) + vec2(.74,-1.7)*t, .19);
            let ripple = grain(p*vec2(.62,1.73) + vec2(-.8,1.3)*t, .54);
            let wave = swell + .6*ripple;
            let river = smoothstep(1.,1.34,v.water);
            let shallows = smoothstep(.08,.26,v.color.g);
            let sea_color = v.color * vec3(.78,.96,1.04) * (1. + large*.34 + wave*.21);
            let stream = mix(vec3(.037,.23,.24),vec3(.018,.12,.168),
                             smoothstep(1.26,1.79,v.water))*(1.+.18*wave);
            base = mix(base,mix(sea_color,stream,river),sea);
            let surf = (1.-smoothstep(.9,1.6,elevation)) * smoothstep(.42,.72,v.water);
            let crest = surf * (1.-smoothstep(.73,.97,v.water+.13*wave));
            let foam = crest * (.29 + .71*smoothstep(-.43,.34,wave+fine));
            base = mix(base,vec3(.69,.91,.83),foam);
            n = normalize(mix(n,vec3(.14*ripple,.24*swell,1.),sea));
            let glitter = pow(max(0., wave*1.25),6.);
            let sky_tint = mix(vec3(.003,.009,.026),vec3(.007,.025,.038),shallows);
            reflection = (sky_tint+glitter*vec3(.6,.52,.38))*sea*(1.-.77*river);
        }
    }
    let light = sunlight_at(v.p);
    let sky = mix(vec3(.34,.225,.14),vec3(.295,.368,.49),n.z*.5+.5);
    let sun = vec3(1.28,1.10,.85) * light * max(0.,dot(n, normalize(SUN)));
    let rgb = display(max(vec3(.001), base*(sky+sun)+reflection*light));
    let luma = dot(rgb,vec3(.2126,.7152,.0722));
    let remembered = mix(mix(rgb, vec3(luma), .46), vec3(.96,.93,.86), .37);
    return vec4(mix(remembered,rgb,live),1.);
}
