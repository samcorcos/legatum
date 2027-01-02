//! Solid models for the tabletop map. Land works, trees, towns and units all come in one pack layout. This reads a pack and
//! checks it, so whatever draws it can trust every number. The host unpacks its pictures ([`Pictures`]): a browser does
//! that away from the page's own thread.
//!
//! A model stands with its foot at 0 in map units: x east, y south, z up. Those axes are left-handed. Triangles run
//! counter-clockwise as seen from outside, so their cross product points inward.
use bytemuck::{Pod, Zeroable};
use serde::Deserialize;
use std::{collections::BTreeMap, ops::Range};

/// Copies one of a pack's pictures, by its file's name, whole into a place on the graphics card. It fails if the picture
/// is missing or has another size than the one it is told.
pub type Pictures<'a> =
    &'a dyn Fn(&str, [u32; 2], wgpu::TexelCopyTextureInfo) -> Result<(), String>;

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct Corner {
    pub position: [f32; 3],
    /// The direction, then how open it lies to the sky (127 for all of it).
    pub normal: [i8; 4],
    pub uv: [u16; 2],
    /// The share of the owner's colour, the gloss, the share of the land's own colour, then whether the land shows through
    /// the picture where that is clear. In the works' pack the last is the part that moves which the corner goes
    /// with (`Pack::round`), 0 for none, and 128 more on what is gone once a work is pillaged.
    pub extra: [u8; 4],
}

/// What a bending corner hangs on: four bones, and their shares of 255.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Pod, Zeroable)]
pub struct Hold {
    pub bones: [u8; 4],
    pub shares: [u8; 4],
}

/// One level of detail: its corners, and its indices counted from the first of them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Level {
    pub corners: Range<u32>,
    pub indices: Range<u32>,
    /// How many of the last indices are only drawn while it grows: its coarser copy, on the way to it (`Pack::from`).
    pub under: u32,
    /// Whether what it grows out of is in the other pack (`Pack::grows_from`), and not the next level of this one.
    pub out: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Model {
    /// Reach from its middle over the ground, and height.
    pub radius: f32,
    pub high: f32,
    /// Finest first.
    pub levels: Vec<Level>,
}

/// The poses of a pack that bends, a row for each: three rows of four numbers a bone.
#[derive(Debug, PartialEq)]
pub struct Bend {
    pub bones: u32,
    /// None in a pack with a `round`, whose corners name their own part.
    pub holds: Vec<Hold>,
    /// None in a finer copy of a unit, which bends by the poses of the unit's own pack.
    pub poses: Vec<f32>,
}

#[derive(Debug)]
pub struct Pack {
    pub models: BTreeMap<String, Model>,
    pub corners: Vec<Corner>,
    pub indices: Vec<u16>,
    pub bend: Option<Bend>,
    /// Where each corner starts from, on the coarser copy that its level grows out of (`growing` in models.wgsl), and in a pack that
    /// bends, how that place hangs. Empty in a pack that does not grow. The last byte says how late a corner of a town goes, and on a unit,
    /// 255 for one that starts or ends in a point.
    pub from: Vec<Corner>,
    pub from_holds: Vec<Hold>,
    /// The pack with the lighter copy of these models, for one that grows.
    pub grows_from: Option<String>,
    /// How its parts move, where it has any: the seconds in which they all come round, and the steps those take. The poses
    /// have a row more than that, the first one again.
    pub round: Option<(f32, u8)>,
    /// The size of `paint.webp`, its sheet.
    pub size: [u32; 2],
    /// The size of optional linear `material.webp` (`RG = tangent normal.xy, B = metallic, A = roughness >= 0.04`),
    /// if declared as `"material": {"size": [w, h]}` in `manifest.json`.
    pub material: Option<[u32; 2]>,
    /// The whole list, for what one kind of model adds to it.
    pub manifest: serde_json::Value,
}

#[derive(Deserialize)]
struct Listed {
    format: u32,
    models: BTreeMap<String, ListedModel>,
    paint: ListedPaint,
    #[serde(default)]
    material: Option<ListedPaint>,
    #[serde(default)]
    bones: u32,
    #[serde(default)]
    poses: usize,
    #[serde(default)]
    round: Option<f32>,
    /// The pack by whose poses this one bends, for a finer copy of a unit (`close_units.rs`).
    #[serde(default)]
    poses_of: Option<String>,
    /// The pack out of which the models of this one grow, in format 2.
    #[serde(default)]
    grows_from: Option<String>,
}
#[derive(Deserialize)]
struct ListedModel {
    radius: f32,
    high: f32,
    levels: Vec<ListedLevel>,
}
#[derive(Deserialize)]
struct ListedLevel {
    corners: [u32; 2],
    indices: [u32; 2],
    #[serde(default)]
    under: u32,
}
#[derive(Deserialize)]
struct ListedPaint {
    size: [u32; 2],
}

/// The largest side of a sheet every graphics device takes.
const SHEET: u32 = 8192;
/// The most bones that fit across one row of poses.
const BONES: u32 = 128;

fn rows<T: Pod>(files: &BTreeMap<String, Vec<u8>>, name: &str) -> Result<Vec<T>, String> {
    let bytes = files.get(name).ok_or_else(|| format!("No {name}"))?;
    if !bytes.len().is_multiple_of(size_of::<T>()) {
        return Err(format!("{name} is cut short"));
    }
    Ok(bytemuck::pod_collect_to_vec(bytes))
}

fn within([first, count]: [u32; 2], len: usize) -> Option<Range<u32>> {
    let end = first.checked_add(count)?;
    (count > 0 && end as usize <= len).then_some(first..end)
}

impl Pack {
    /// The pack of this name. Only the land works and the built wonders, which stand stiff, have parts that come round: nothing
    /// that bends may go without its skin.
    pub fn named(name: &str, files: &BTreeMap<String, Vec<u8>>) -> Result<Self, String> {
        let pack = Self::read(files)?;
        let of = pack.manifest.get("poses_of").and_then(|v| v.as_str());
        let light = super::close_units::light(name);
        if of != light {
            return Err("Poses of another pack".into());
        }
        if light.is_some() {
            pack.grows_as_a_unit(light)?;
        }
        match pack.round {
            Some(_) if name != "works" && !name.starts_with("landmark-") => {
                Err("Parts that move, outside the land works and built wonders".into())
            }
            _ => Ok(pack),
        }
    }

    /// Whether each model of a unit's finer copy can grow out of its lighter one: in two levels, each with the coarser copy below it.
    fn grows_as_a_unit(&self, light: Option<&str>) -> Result<(), String> {
        if self.grows_from.as_deref() != light {
            return Err("It does not grow out of its own unit".into());
        }
        for (name, model) in &self.models {
            let sound = |l: &Level| {
                let from = &self.from[l.corners.start as usize..l.corners.end as usize];
                let named = &self.indices[l.indices.start as usize..l.indices.end as usize];
                let (own, below) = named.split_at(named.len() - l.under as usize);
                // The coarser copy's corners start under an open sky of less than nothing (`grown` in models.wgsl).
                let coarser = |&i: &u16| from[usize::from(i)].normal[3] < 0;
                from.len() <= 1 << 16
                    && !below.is_empty()
                    && below.iter().all(coarser)
                    && !own.iter().any(coarser)
            };
            if model.levels.len() != 2 || !model.levels.iter().all(sound) {
                return Err(format!("{name} has no two levels that grow"));
            }
        }
        Ok(())
    }

    fn sized(size: [u32; 2]) -> Result<[u32; 2], String> {
        if size.iter().any(|s| !(1..=SHEET).contains(s)) {
            return Err(format!("A sheet of {size:?}"));
        }
        Ok(size)
    }

    pub fn read(files: &BTreeMap<String, Vec<u8>>) -> Result<Self, String> {
        let list = files.get("manifest.json").ok_or("No manifest.json")?;
        let manifest: serde_json::Value =
            serde_json::from_slice(list).map_err(|e| format!("manifest.json: {e}"))?;
        let list = Listed::deserialize(&manifest).map_err(|e| format!("manifest.json: {e}"))?;
        if !matches!(list.format, 1 | 2) || (list.format == 2) != list.grows_from.is_some() {
            return Err(format!("Pack format {} is not known", list.format));
        }
        let material = list.material.map(|m| Self::sized(m.size)).transpose()?;
        let corners: Vec<Corner> = rows(files, "mesh.v")?;
        let indices: Vec<u16> = rows(files, "mesh.i")?;
        if !corners.iter().flat_map(|c| c.position).all(f32::is_finite) {
            return Err("A corner lies nowhere".into());
        }
        let grows = list.grows_from.is_some();
        let from: Vec<Corner> = if grows {
            rows(files, "from.v")?
        } else {
            vec![]
        };
        if grows
            && (from.len() != corners.len()
                || !from.iter().flat_map(|c| c.position).all(f32::is_finite))
        {
            return Err("from.v is damaged".into());
        }
        let mut models = BTreeMap::new();
        for (name, m) in list.models {
            let level = |l: ListedLevel| {
                let own = Level {
                    corners: within(l.corners, corners.len())?,
                    indices: within(l.indices, indices.len())?,
                    under: l.under,
                    out: false,
                };
                let named = &indices[own.indices.start as usize..own.indices.end as usize];
                let whole = named.len().is_multiple_of(3)
                    && l.under.is_multiple_of(3)
                    && l.under < l.indices[1]
                    && named.iter().all(|&i| u32::from(i) < l.corners[1]);
                whole.then_some(own)
            };
            let mut levels: Option<Vec<_>> = m.levels.into_iter().map(level).collect();
            if let Some(last) = levels.as_mut().and_then(|l| l.last_mut()) {
                last.out = true;
            }
            let levels = levels
                .filter(|l| !l.is_empty() && m.radius > 0. && m.high > 0.)
                .ok_or_else(|| format!("{name} is damaged"))?;
            let (radius, high) = (m.radius, m.high);
            models.insert(
                name,
                Model {
                    radius,
                    high,
                    levels,
                },
            );
        }
        if models.is_empty() {
            return Err("An empty pack".into());
        }
        if grows && list.bones > 0 && list.poses_of.is_none() {
            return Err("Only a copy that bends by another pack's poses can grow".into());
        }
        let bend = match (list.bones, list.round) {
            (0, None) => None,
            (0, Some(_)) => return Err("A round without parts".into()),
            (bones, None) => {
                let holds = rows(files, "skin.v")?;
                if list.poses_of.is_some() {
                    let bend = Bend {
                        bones,
                        holds,
                        poses: vec![],
                    };
                    let from_holds = if grows {
                        rows(files, "from.s")?
                    } else {
                        vec![]
                    };
                    let was = Bend {
                        bones,
                        holds: from_holds,
                        poses: vec![],
                    };
                    if bones > BONES
                        || !bend.holds(corners.len())
                        || !was.holds(if grows { corners.len() } else { 0 })
                    {
                        return Err("skin.v or from.s is damaged".into());
                    }
                    return Self::sized(list.paint.size).map(|size| Self {
                        models,
                        corners,
                        indices,
                        bend: Some(bend),
                        from,
                        from_holds: was.holds,
                        grows_from: list.grows_from,
                        round: None,
                        size,
                        material,
                        manifest,
                    });
                }
                Some(Bend::read(files, bones, list.poses, holds, corners.len())?)
            }
            (bones, Some(_)) => {
                let part = |c: &Corner| u32::from(c.extra[3] % 128) < bones;
                if !corners.iter().all(part) {
                    return Err("A corner names a missing part".into());
                }
                let bend = Bend::read(files, bones, list.poses, vec![], 0)?;
                let wide = bones as usize * 12;
                let (first, last) = (&bend.poses[..wide], &bend.poses[bend.poses.len() - wide..]);
                if first.iter().zip(last).any(|(a, b)| (a - b).abs() >= 1e-4) {
                    return Err("Parts that jump as they come round".into());
                }
                Some(bend)
            }
        };
        let steps = u8::try_from(list.poses.saturating_sub(1)).unwrap_or(0);
        if list
            .round
            .is_some_and(|s| !s.is_finite() || s <= 0. || steps < 2)
        {
            return Err("Parts that do not come round".into());
        }
        let size = Self::sized(list.paint.size)?;
        Ok(Self {
            models,
            corners,
            indices,
            bend,
            from,
            from_holds: vec![],
            grows_from: list.grows_from,
            round: list.round.map(|seconds| (seconds, steps)),
            size,
            material,
            manifest,
        })
    }
}

impl Bend {
    /// Whether each of so many corners hangs whole on bones that are there.
    fn holds(&self, corners: usize) -> bool {
        let held = |h: &Hold| {
            h.bones.iter().all(|&b| u32::from(b) < self.bones)
                && h.shares.iter().map(|&s| u32::from(s)).sum::<u32>() == 255
        };
        self.holds.len() == corners && self.holds.iter().all(held)
    }

    fn read(
        files: &BTreeMap<String, Vec<u8>>,
        bones: u32,
        count: usize,
        holds: Vec<Hold>,
        corners: usize,
    ) -> Result<Self, String> {
        let own = Self {
            bones,
            holds,
            poses: rows(files, "poses.f32")?,
        };
        if !own.holds(corners) {
            return Err("skin.v is damaged".into());
        }
        let whole = count.checked_mul(bones as usize * 12);
        if bones > BONES || count == 0 || whole != Some(own.poses.len()) {
            return Err("poses.f32 does not match its list".into());
        }
        if !own.poses.iter().all(|v| v.is_finite()) {
            return Err("A bone lies nowhere".into());
        }
        Ok(own)
    }
}

/// The files of a pack in this repository.
#[cfg(test)]
pub(crate) fn files(name: &str) -> BTreeMap<String, Vec<u8>> {
    let packs = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/tabletop");
    let list = std::fs::read_dir(packs.join(name)).unwrap_or_else(|e| panic!("{name}: {e}"));
    list.map(|f| f.unwrap())
        .map(|f| {
            let name = f.file_name().into_string().unwrap();
            (name, std::fs::read(f.path()).unwrap())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    type Files = BTreeMap<String, Vec<u8>>;

    /// A pyramid of three sides, and a lighter level of one triangle.
    fn pyramid(bends: bool) -> Files {
        let corner = |x: f32, y: f32, z: f32| Corner {
            position: [x, y, z],
            normal: [0, 0, 127, 127],
            uv: [0, u16::MAX],
            extra: [0; 4],
        };
        let corners = [
            corner(0., 0., 9.),
            corner(5., 0., 0.),
            corner(-3., 4., 0.),
            corner(-3., -4., 0.),
        ];
        let mut mesh = corners.to_vec();
        mesh.extend(&corners[..3]);
        let order: [u16; 12] = [0, 2, 1, 0, 3, 2, 0, 1, 3, 0, 2, 1];
        let mut list = serde_json::json!({"format": 1, "paint": {"size": [4, 2]}, "models": {"rock": {
            "radius": 5, "high": 9, "levels": [
                {"corners": [0, 4], "indices": [0, 9]}, {"corners": [4, 3], "indices": [9, 3]}]}}});
        let mut files = Files::from([
            ("mesh.v".into(), bytemuck::cast_slice(&mesh).to_vec()),
            ("mesh.i".into(), bytemuck::cast_slice(&order).to_vec()),
        ]);
        if bends {
            (list["bones"], list["poses"]) = (2.into(), 3.into());
            let hold = Hold {
                bones: [0, 1, 0, 0],
                shares: [200, 55, 0, 0],
            };
            files.insert("skin.v".into(), bytemuck::cast_slice(&[hold; 7]).to_vec());
            files.insert("poses.f32".into(), vec![0; 3 * 2 * 48]);
        }
        files.insert("manifest.json".into(), list.to_string().into_bytes());
        files
    }

    #[test]
    fn a_pack_comes_back_as_it_was_written() {
        let pack = Pack::read(&pyramid(false)).unwrap();
        let rock = &pack.models["rock"];
        assert_eq!((rock.radius, rock.high), (5., 9.));
        assert_eq!(
            (&rock.levels[1].corners, &rock.levels[1].indices),
            (&(4..7), &(9..12))
        );
        assert_eq!(pack.corners[1].position, [5., 0., 0.]);
        assert_eq!(pack.size, [4, 2]);
        assert!(pack.bend.is_none());
        let bend = Pack::read(&pyramid(true)).unwrap().bend.unwrap();
        assert_eq!((bend.bones, bend.holds.len(), bend.poses.len()), (2, 7, 72));
    }

    /// A pack's files, its list changed.
    fn relisted(name: &str, change: impl Fn(&mut serde_json::Value)) -> Files {
        let mut own = files(name);
        let mut list = serde_json::from_slice(&own["manifest.json"]).unwrap();
        change(&mut list);
        own.insert("manifest.json".into(), serde_json::to_vec(&list).unwrap());
        own
    }

    #[test]
    fn only_what_stands_stiff_has_parts_that_come_round() {
        let read = |name: &str, files: &Files| Pack::named(name, files).map(|_| ());
        for name in ["works", "landmark-grandcanal", "landmark-venetianarsenal"] {
            read(name, &files(name)).unwrap();
        }
        read("unit-panzer", &files("unit-panzer")).unwrap();
        // A unit can't get by without its skin, whatever its list says.
        let mut unit = relisted("unit-panzer", |l| l["round"] = 24.into());
        assert!(read("unit-panzer", &unit).is_err());
        unit.remove("skin.v");
        assert!(read("unit-panzer", &unit).is_err());
        let mut bare = files("unit-panzer");
        bare.remove("skin.v");
        assert!(read("unit-panzer", &bare).is_err());
    }

    #[test]
    fn parts_that_do_not_come_round_are_refused() {
        let refused = |files: &Files| Pack::named("works", files).unwrap_err();
        // The last row's last part, a little to one side.
        let mut jump = files("works");
        let poses = jump.get_mut("poses.f32").unwrap();
        let at = poses.len() - 4;
        poses[at..].copy_from_slice(&0.01f32.to_le_bytes());
        assert!(refused(&jump).contains("jump"));
        for round in [0., -1.] {
            assert!(refused(&relisted("works", |l| l["round"] = round.into())).contains("round"));
        }
        // A part more than there are.
        let mut astray = files("works");
        astray.get_mut("mesh.v").unwrap()[23] = 120;
        assert!(refused(&astray).contains("missing part"));
        assert!(Pack::named("works", &relisted("works", |l| l["bones"] = 0.into())).is_err());
    }

    #[test]
    fn a_damaged_pack_is_refused() {
        type Harm = fn(&mut Files);
        fn relist(files: &mut Files, from: &str, to: &str) {
            let list = files.get_mut("manifest.json").unwrap();
            let text = String::from_utf8(list.clone()).unwrap();
            assert!(text.contains(from), "{text}");
            *list = text.replace(from, to).into_bytes();
        }
        let harms: [(&str, Harm); 12] = [
            ("no list", |f| drop(f.remove("manifest.json"))),
            ("half a corner", |f| {
                f.get_mut("mesh.v").unwrap().truncate(100)
            }),
            ("a missing level", |f| {
                f.get_mut("mesh.v").unwrap().truncate(96)
            }),
            ("a corner of another level", |f| {
                f.get_mut("mesh.i").unwrap()[18] = 3
            }),
            ("a corner nowhere", |f| {
                f.get_mut("mesh.v").unwrap()[..4].copy_from_slice(&f32::NAN.to_le_bytes())
            }),
            ("a later format", |f| {
                relist(f, "\"format\":1", "\"format\":2")
            }),
            ("a range past the end of all numbers", |f| {
                relist(f, "[9,3]", "[4294967295,3]")
            }),
            ("an empty sheet", |f| relist(f, "[4,2]", "[4,0]")),
            ("no levels", |f| relist(f, "\"high\":9", "\"high\":0")),
            ("a bone that is not there", |f| {
                f.get_mut("skin.v").unwrap()[1] = 2
            }),
            ("shares past the whole", |f| {
                f.get_mut("skin.v").unwrap()[4] = 201
            }),
            ("half a pose", |f| {
                f.get_mut("poses.f32").unwrap().truncate(240)
            }),
        ];
        for (what, harm) in harms {
            let mut files = pyramid(true);
            assert!(Pack::read(&files).is_ok());
            harm(&mut files);
            assert!(Pack::read(&files).is_err(), "{what}");
        }
    }

    #[test]
    fn optional_material_sheet_is_validated_and_resolved() {
        let with_material = |entry: Option<serde_json::Value>| {
            let mut files = pyramid(false);
            let mut list: serde_json::Value =
                serde_json::from_slice(&files["manifest.json"]).unwrap();
            if let Some(val) = entry {
                list["material"] = val;
            }
            files.insert("manifest.json".into(), list.to_string().into_bytes());
            files
        };
        assert_eq!(Pack::read(&with_material(None)).unwrap().material, None);
        assert_eq!(
            Pack::read(&with_material(Some(serde_json::json!(null))))
                .unwrap()
                .material,
            None
        );
        assert_eq!(
            Pack::read(&with_material(Some(serde_json::json!({"size": [8, 4]}))))
                .unwrap()
                .material,
            Some([8, 4])
        );
        for bad in [
            serde_json::json!(true),
            serde_json::json!({}),
            serde_json::json!("material.webp"),
            serde_json::json!({"size": [0, 4]}),
            serde_json::json!({"size": [99999, 4]}),
            serde_json::json!({"size": [4]}),
        ] {
            assert!(
                Pack::read(&with_material(Some(bad.clone()))).is_err(),
                "{bad}"
            );
        }
    }
}
