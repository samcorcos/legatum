//! The page compiles the heaviest shaders ahead of time, off the main thread, by a list of its own: `precompileHeavyShaders` in
//! app/src/map/mapSurface.ts. The browser refuses a pipeline there that leaves out something its shader reads, and says nothing.
//! The game then stands still for seconds at its first start, while the same shader compiles.

use wgpu::naga::{
    AddressSpace, ImageClass, ImageDimension, ScalarKind, TypeInner,
    front::wgsl,
    valid::{Capabilities, ValidationFlags, Validator},
};

const PAGE: &str = include_str!("../../../../app/src/map/mapSurface.ts");

/// What stands between two marks, from a place on.
fn between<'a>(text: &'a str, from: &str, to: &str) -> &'a str {
    let rest = text.split_once(from).expect(from).1;
    rest.split_once(to).expect(to).0
}

/// The items of a list up to its closing bracket.
fn items(list: &str) -> Vec<&str> {
    let (mut depth, mut start, mut out) = (0, 0, vec![]);
    for (i, c) in list.char_indices() {
        match c {
            '[' | '{' => depth += 1,
            ']' | '}' if depth > 0 => depth -= 1,
            ',' | ']' if depth == 0 => {
                out.extend(Some(list[start..i].trim()).filter(|t| !t.is_empty()));
                start = i + 1;
                if c == ']' {
                    return out;
                }
            }
            _ => {}
        }
    }
    panic!("no end to {list}")
}

/// What one entry of a group holds, in the page's words.
fn listed(item: &str) -> String {
    if item == "null" {
        return String::new();
    }
    let text = match item.starts_with('{') {
        true => item,
        false => between(PAGE, &format!("const {item} = "), ";\n"),
    };
    let word = |name: &str| between(text, &format!("{name}: '"), "'");
    if text.contains("buffer:") {
        "uniform".into()
    } else if text.contains("sampler:") {
        format!("sampler {}", word("type") == "comparison")
    } else {
        let kind = word("sampleType").trim_start_matches("unfilterable-");
        let many = text.contains("multisampled: true");
        format!("{kind} {} {many}", word("viewDimension"))
    }
}

/// The same of what a shader declares.
fn declared(space: AddressSpace, ty: &TypeInner) -> String {
    match *ty {
        TypeInner::Sampler { comparison } => format!("sampler {comparison}"),
        TypeInner::Image {
            dim: ImageDimension::D2,
            arrayed,
            class,
        } => {
            let (kind, many) = match class {
                ImageClass::Depth { multi } => ("depth", multi),
                ImageClass::Sampled { kind, multi } => match kind {
                    ScalarKind::Float => ("float", multi),
                    ScalarKind::Uint => ("uint", multi),
                    _ => panic!("{kind:?}"),
                },
                _ => panic!("{class:?}"),
            };
            format!("{kind} {} {many}", if arrayed { "2d-array" } else { "2d" })
        }
        _ if space == AddressSpace::Uniform => "uniform".into(),
        _ => panic!("{ty:?}"),
    }
}

#[test]
fn the_page_lists_all_that_its_shaders_read() {
    let names = ["ground", "models", "casters", "halve", "finish"];
    let sources = super::Board::heavy_shader_sources();
    let modules = sources.each_ref().map(|source| {
        let module = wgsl::parse_str(source).unwrap();
        let info = Validator::new(ValidationFlags::all(), Capabilities::all())
            .validate(&module)
            .unwrap();
        (module, info)
    });
    let all = between(PAGE, "await Promise.all([", "\n      ]);");
    let (long, short) = all.split_at(all.find("flat(").unwrap());
    let long = long.split("build({").skip(1);
    // The finer copies, which follow in the background. All but the sun's go through one helper.
    let helper = between(PAGE, "const growing = (", "\n          });");
    let later = between(PAGE, "following = Promise.allSettled([", "\n        ])");
    let sun = between(later, "build({", "}),");
    let later: Vec<String> = later
        .split(" growing(")
        .skip(1)
        .map(|p| format!("{helper} {}", p.split_once(',').unwrap().0))
        .chain([sun.to_string()])
        .collect();
    let pipelines: Vec<[&str; 2]> = long
        .map(|p| [between(p, "layout: ", ","), p])
        .chain(
            short
                .split("flat(")
                .skip(1)
                .map(|p| [between(p, "", ","), p]),
        )
        .chain(later.iter().map(|p| [between(p, "layout: ", ","), &**p]))
        .collect();
    assert_eq!(pipelines.len(), 25, "a pipeline of the page was not read");
    for [layout, text] in pipelines {
        let groups = format!("const {layout} = device.createPipelineLayout({{ bindGroupLayouts: [");
        let groups: Vec<Vec<String>> = items(between(PAGE, &groups, ");"))
            .into_iter()
            .map(|g| {
                let list = PAGE.split_once(&format!("const {g} = bgl([")).expect(g).1;
                items(list).into_iter().map(listed).collect()
            })
            .collect();
        let of =
            |m: &&str| text.contains(&format!("module: {m},")) || text.contains(&format!(" {m},"));
        let at = names.iter().position(of).expect(text);
        let (module, info) = &modules[at];
        let mut read = 0;
        for (i, entry) in module.entry_points.iter().enumerate() {
            if !text.contains(&format!("'{}'", entry.name)) {
                continue;
            }
            read += 1;
            for (handle, global) in module.global_variables.iter() {
                let Some(at) = global.binding else { continue };
                if info.get_entry_point(i)[handle].is_empty() {
                    continue;
                }
                let wanted = declared(global.space, &module.types[global.ty].inner);
                let given = groups.get(at.group as usize);
                let given = given.and_then(|g| g.get(at.binding as usize));
                assert_eq!(
                    given,
                    Some(&wanted),
                    "{} reads {:?} at {at:?}: add it to {layout} in mapSurface.ts, as it is in Rust",
                    entry.name,
                    global.name,
                );
            }
        }
        assert!(read > 0, "no shader found for {text}");
    }
}
