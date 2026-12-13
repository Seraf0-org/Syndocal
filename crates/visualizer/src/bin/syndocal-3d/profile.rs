//! Only the archive chosen by the user is opened. Show paths and model names
//! never become filesystem paths, including when loading a saved project.
use crate::{
    geometry::{add, vec3, vertex, Batch, V},
    show::Show,
};
use gdtf::{ModelArchive, ModelDescription};
use protocol::{GeometrySummary, PatchedFixtureSummary};
use std::{
    collections::{HashMap, HashSet},
    path::Path,
};
use visualizer::{
    build_fixture_model_3ds_mesh, build_fixture_model_glb_mesh, build_fixture_model_obj_mesh,
    build_fixture_model_primitive_mesh, build_fixture_model_render_plans,
    build_visualizer_scene_from_snapshot, FixtureModelPrimitiveMesh, FixtureModelRenderPlan,
    VisualizerSnapshot,
};

const GRAPHITE: V = [0.08, 0.09, 0.105];
const MAX_VERTICES: usize = 1_500_000;
const TOO_LARGE: &str = "GDTF model exceeds the viewer's mesh limits";

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Joints {
    pub pan: V,
    pub tilt: V,
}

// Match the mounting order in visualizer::rotate_vec3, before live DMX.
pub(crate) fn mounting(f: &PatchedFixtureSummary) -> impl Fn(V) -> V {
    let (sp, cp) = f.rotation.pitch.to_radians().sin_cos();
    let (sy, cy) = f.rotation.yaw.to_radians().sin_cos();
    let (sr, cr) = f.rotation.roll.to_radians().sin_cos();
    move |[x, y, z]: V| {
        let (y, z) = (y * cp - z * sp, y * sp + z * cp);
        let (x, z) = (x * cy + z * sy, -x * sy + z * cy);
        [x * cr - y * sr, x * sr + y * cr, z]
    }
}

// Only a single unambiguous pan -> tilt chain is articulated. Multiple
// independent heads or missing control mappings retain a stationary shell.
pub fn joints(f: &PatchedFixtureSummary) -> Option<Joints> {
    articulation(f, &f.geometries).map(|(pivots, _)| pivots)
}

fn articulation<'a>(
    f: &PatchedFixtureSummary,
    geometries: &'a [GeometrySummary],
) -> Option<(Joints, HashMap<&'a str, f32>)> {
    let by_name: HashMap<_, _> = geometries.iter().map(|g| (g.name.as_str(), g)).collect();
    if by_name.len() != geometries.len() {
        return None;
    }
    let axis = |attr: &str| {
        let mut controls = f
            .controls
            .iter()
            .filter(|c| c.attribute.eq_ignore_ascii_case(attr));
        let name = controls.next()?.geometry.as_deref()?.trim();
        let g = *by_name.get(name)?;
        (controls.next().is_none() && !name.is_empty() && g.kind.eq_ignore_ascii_case("Axis"))
            .then_some(g.name.as_str())
    };
    let pan = axis("Pan")?;
    let tilt = axis("Tilt")?;
    let lineage = |name: &str| {
        let mut node = *by_name.get(name)?;
        let mut chain = vec![node];
        while let Some(parent) = node.parent.as_deref() {
            // Same depth as the visualizer's geometry transform walk.
            if chain.len() >= 32 {
                return None;
            }
            node = *by_name.get(parent)?;
            chain.push(node);
        }
        Some(chain)
    };
    let chain = lineage(tilt)?;
    let pan_index = chain.iter().position(|g| g.name == pan)?;
    if pan_index == 0 {
        return None;
    }
    let rotate = mounting(f);
    let pivot = |path: &[&GeometrySummary]| {
        // Transform the origin from the joint's frame through its parents.
        let mut p = [0_f32, 0., 0., 1.];
        for g in path {
            p = std::array::from_fn(|r| (0..4).map(|c| g.matrix[4 * r + c] * p[c]).sum());
        }
        let world = add(vec3(f.position), rotate([p[0], p[1], p[2]]));
        world
            .iter()
            .all(|v| v.is_finite() && v.abs() <= 1_000_000.)
            .then_some(world)
    };
    let pivots = Joints {
        pan: pivot(&chain[pan_index..])?,
        tilt: pivot(&chain)?,
    };
    let mut tags = HashMap::new();
    for g in geometries {
        let mut tag = 0.;
        for ancestor in lineage(&g.name)? {
            if ancestor.name == tilt {
                tag = -2.;
                break;
            }
            if ancestor.name == pan {
                tag = -1.;
                break;
            }
        }
        tags.insert(g.name.as_str(), tag);
    }
    Some((pivots, tags))
}

pub fn load(path: &Path, show: &mut Show) -> Result<Vec<(u64, Batch)>, String> {
    if !path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("gdtf"))
    {
        return Err("Select a .gdtf file".into());
    }
    let (mut archive, profile) = ModelArchive::open(path).map_err(|e| e.to_string())?;
    import(show, profile, |name| {
        archive.model_file(name).map_err(|e| e.to_string())
    })
}

fn matches_profile(f: &PatchedFixtureSummary, profile: &ModelDescription) -> bool {
    !profile.manufacturer.is_empty()
        && !profile.name.is_empty()
        && f.manufacturer
            .trim()
            .eq_ignore_ascii_case(&profile.manufacturer)
        && f.profile_name.trim().eq_ignore_ascii_case(&profile.name)
        && (profile.mode_names.is_empty()
            || profile
                .mode_names
                .iter()
                .any(|m| !m.is_empty() && m.eq_ignore_ascii_case(f.mode_name.trim())))
}

fn import(
    show: &mut Show,
    mut profile: ModelDescription,
    mut read: impl FnMut(&str) -> Result<Option<Vec<u8>>, String>,
) -> Result<Vec<(u64, Batch)>, String> {
    let fixtures = &mut show.patch.fixtures;
    let matched: Vec<_> = fixtures
        .iter()
        .enumerate()
        .filter_map(|(i, f)| matches_profile(f, &profile).then_some(i))
        .collect();
    let Some(&first) = matched.first() else {
        return Err("No patched fixture matches this GDTF manufacturer, name and mode".into());
    };
    if matched.len().saturating_mul(profile.geometries.len()) > 16_384
        || matched
            .iter()
            .any(|&i| fixtures[i].profile_source_path.len() > 2048)
    {
        return Err(TOO_LARGE.into());
    }
    let mut names = HashSet::new();
    for geo in &mut profile.geometries {
        if !names.insert(&geo.name) {
            return Err("Ambiguous GDTF geometry names".into());
        }
        if geo
            .matrix
            .iter()
            .any(|v| !v.is_finite() || v.abs() > 10_000.)
            || geo
                .model_dimensions
                .is_some_and(|d| vec3(d).iter().any(|v| !(0.0..=10_000.).contains(v)))
        {
            return Err("Invalid GDTF geometry transform or dimensions".into());
        }
        // A file takes precedence, even with PrimitiveType="Undefined".
        if geo.model_file.is_some() {
            geo.model_primitive = None;
        }
    }

    // Project one unmounted fixture. Decode each part once for the entire
    // patch, keeping the original Show intact until every part has succeeded.
    let mut fixture = fixtures[first].clone();
    fixture.profile_source_path.clear();
    fixture.position = Default::default();
    fixture.rotation = Default::default();
    fixture.geometries = profile.geometries;
    let snapshot = VisualizerSnapshot {
        fixtures: vec![fixture],
        dmx_previews: vec![],
        primary_dmx_universe: 1,
        primary_dmx_values: vec![],
        video_outputs: vec![],
        stage_objects: vec![],
    };
    let scene = build_visualizer_scene_from_snapshot(&snapshot, Default::default());
    let mut parts = Vec::new();
    let mut count = 0;
    let mut files = 0;
    for plan in build_fixture_model_render_plans(&scene) {
        let mesh = if let Some(name) = &plan.model_file {
            files += 1;
            if files > 128 {
                return Err(TOO_LARGE.into());
            }
            embedded_mesh(&plan, name, &mut read)?
        } else if let Some(mesh) = build_fixture_model_primitive_mesh(&plan) {
            mesh
        } else {
            continue;
        };
        count += mesh.indices.len();
        if count > MAX_VERTICES / matched.len() {
            return Err(TOO_LARGE.into());
        }
        parts.push(mesh);
    }
    if count == 0 {
        return Err("This GDTF has no renderable model".into());
    }

    let mut result = Vec::with_capacity(matched.len());
    for &i in &matched {
        let f = &fixtures[i];
        let mut batch = Batch(Vec::with_capacity(count));
        let rotate = mounting(f);
        // Different patched modes can map the same model to different axes.
        let axes = articulation(f, &snapshot.fixtures[0].geometries);
        for part in &parts {
            let tag = axes
                .as_ref()
                .and_then(|(_, tags)| tags.get(part.geometry_name.as_str()))
                .copied()
                .unwrap_or(0.);
            for &index in &part.indices {
                let v = &part.vertices[index as usize];
                let p = add(vec3(f.position), rotate(vec3(v.position)));
                let n = rotate(vec3(v.normal));
                if p.iter()
                    .chain(&n)
                    .any(|x| !x.is_finite() || x.abs() > 1_000_000.)
                {
                    return Err("Invalid GDTF model coordinates".into());
                }
                batch.0.push(vertex(p, n, GRAPHITE, tag));
            }
        }
        result.push((f.id, batch));
    }
    for i in matched {
        fixtures[i]
            .geometries
            .clone_from(&snapshot.fixtures[0].geometries);
    }
    Ok(result)
}

fn embedded_mesh(
    plan: &FixtureModelRenderPlan,
    name: &str,
    read: &mut impl FnMut(&str) -> Result<Option<Vec<u8>>, String>,
) -> Result<FixtureModelPrimitiveMesh, String> {
    // Standard File values omit the extension. The archive reader matches
    // nested members such as models/gltf/head.glb without extracting them.
    let formats = ["glb", "3ds", "obj"];
    let explicit = name
        .rsplit_once('.')
        .map(|(_, s)| s.to_ascii_lowercase())
        .filter(|ext| formats.contains(&ext.as_str()));
    for format in formats {
        let candidate = match &explicit {
            Some(ext) if ext != format => continue,
            Some(_) => name.to_owned(),
            None => format!("{name}.{format}"),
        };
        let Some(bytes) = read(&candidate)? else {
            continue;
        };
        return match format {
            "glb" => {
                check_glb(&bytes)?;
                build_fixture_model_glb_mesh(plan, &bytes)
                    .map_err(|e| format!("Invalid GLB · {e:?}"))
            }
            "3ds" => {
                let mut budget = MAX_VERTICES;
                check_3ds(&bytes, 0, &mut budget)?;
                build_fixture_model_3ds_mesh(plan, &bytes)
                    .map_err(|e| format!("Invalid 3DS · {e:?}"))
            }
            _ => {
                let text = std::str::from_utf8(&bytes).map_err(|_| "Invalid OBJ encoding")?;
                let mut budget = MAX_VERTICES;
                for line in text.lines() {
                    if line.len() > 64 * 1024 {
                        return Err(TOO_LARGE.into());
                    }
                    let mut words = line
                        .split('#')
                        .next()
                        .unwrap_or_default()
                        .split_whitespace();
                    if words.next() == Some("f") {
                        budget = budget
                            .checked_sub(words.count().saturating_sub(2) * 3)
                            .ok_or(TOO_LARGE)?;
                    }
                }
                build_fixture_model_obj_mesh(plan, &bytes)
                    .map_err(|e| format!("Invalid OBJ · {e:?}"))
            }
        };
    }
    Err(format!("No embedded GLB, 3DS or OBJ for {name}"))
}

// The mesh library reserves from glTF accessor counts and follows node
// references recursively. Check expansion, not just the compressed byte size.
fn check_glb(bytes: &[u8]) -> Result<(), &'static str> {
    const BAD: &str = "Invalid GLB structure";
    if bytes.len() < 20 || &bytes[16..20] != b"JSON" {
        return Err(BAD);
    }
    let size = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
    if size > 1024 * 1024 {
        return Err(TOO_LARGE);
    }
    let doc: serde_json::Value =
        serde_json::from_slice(bytes.get(20..20 + size).ok_or(BAD)?).map_err(|_| BAD)?;
    let accessors = doc["accessors"].as_array().ok_or(BAD)?;
    let views = doc["bufferViews"].as_array().ok_or(BAD)?;
    for item in accessors.iter().chain(views) {
        for key in ["byteOffset", "byteLength", "byteStride"] {
            if item[key].as_u64().unwrap_or(0) > bytes.len() as u64 {
                return Err(BAD);
            }
        }
    }
    let count = |index: &serde_json::Value| -> Result<u64, &'static str> {
        let n = accessors
            .get(index.as_u64().ok_or(BAD)? as usize)
            .and_then(|a| a["count"].as_u64())
            .ok_or(BAD)?;
        if n > MAX_VERTICES as u64 {
            return Err(TOO_LARGE);
        }
        Ok(n)
    };
    let mut sizes = Vec::new();
    let mut budget = MAX_VERTICES as u64 * 2;
    for mesh in doc["meshes"].as_array().ok_or(BAD)? {
        let mut size = 0;
        for part in mesh["primitives"].as_array().ok_or(BAD)? {
            if part["mode"].as_u64().unwrap_or(4) != 4 {
                return Err("GLB requires triangle meshes");
            }
            let positions = count(&part["attributes"]["POSITION"])?;
            let indices = part
                .get("indices")
                .map(count)
                .transpose()?
                .unwrap_or(positions);
            size += positions + indices;
        }
        budget = budget.checked_sub(size).ok_or(TOO_LARGE)?;
        sizes.push(size);
    }
    if let Some(nodes) = doc["nodes"].as_array() {
        if nodes.len() > 128 {
            return Err(TOO_LARGE);
        }
        let mut budget = MAX_VERTICES as u64 * 2;
        for node in nodes {
            if let Some(i) = node["mesh"].as_u64() {
                budget = budget
                    .checked_sub(*sizes.get(i as usize).ok_or(BAD)?)
                    .ok_or(TOO_LARGE)?;
            }
        }
    }
    Ok(())
}

// Bound the 3DS decoder's recursive container walk and the face expansion
// before decoding. A second vertex list could invalidate earlier face indices.
fn check_3ds(mut bytes: &[u8], depth: usize, budget: &mut usize) -> Result<(), &'static str> {
    const BAD: &str = "Invalid 3DS structure";
    if depth > 16 {
        return Err(TOO_LARGE);
    }
    let mut vertices = false;
    while !bytes.is_empty() {
        let header = bytes.get(..6).ok_or(BAD)?;
        let id = u16::from_le_bytes(header[..2].try_into().unwrap());
        let size = u32::from_le_bytes(header[2..].try_into().unwrap()) as usize;
        let data = bytes.get(6..size).ok_or(BAD)?;
        match id {
            0x4d4d | 0x3d3d | 0x4100 => check_3ds(data, depth + 1, budget)?,
            0x4000 => {
                let name_len = data.iter().position(|&b| b == 0).ok_or(BAD)?;
                check_3ds(&data[name_len + 1..], depth + 1, budget)?;
            }
            0x4110 if vertices => return Err(BAD),
            0x4110 => vertices = true,
            0x4120 => {
                let faces = u16::from_le_bytes(data.get(..2).ok_or(BAD)?.try_into().unwrap());
                *budget = budget.checked_sub(faces as usize * 3).ok_or(TOO_LARGE)?;
            }
            _ => {}
        }
        bytes = &bytes[size..];
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn profile() -> ModelDescription {
        let model = gdtf::parse_description_xml(
            "memory://test",
            r#"<FixtureType Manufacturer="Example" Name="Spot">
               <Models><Model Name="Case" File="housing" PrimitiveType="Undefined"/></Models>
               <Geometries>
                 <Geometry Name="Root" Position="{1,0,0,1}{0,1,0,0}{0,0,1,0}{0,0,0,1}">
                   <Geometry Name="Body" Model="Case"/>
                 </Geometry>
               </Geometries>
            </FixtureType>"#,
        )
        .unwrap();
        ModelDescription {
            manufacturer: model.manufacturer,
            name: model.name,
            mode_names: vec!["Full".into()],
            geometries: model.geometries,
        }
    }

    fn patch() -> Show {
        let mut show = Show::demo();
        let fixtures = &mut show.patch.fixtures;
        fixtures.truncate(4);
        for f in &mut *fixtures {
            f.profile_source_path = "untrusted.gdtf".into();
            f.manufacturer = "Example".into();
            f.profile_name = "Spot".into();
            f.mode_name = "Full".into();
            f.rotation = Default::default();
            f.position = Default::default();
        }
        fixtures[1].rotation.yaw = 90.;
        fixtures[1].position.x = 10.;
        fixtures[2].manufacturer = "Other".into();
        fixtures[3].mode_name = "Basic".into();
        show
    }

    #[test]
    fn embedded_mesh_is_decoded_once_and_mounted_for_each_exact_match() {
        let mut show = patch();
        let before = show.patch.clone();
        let mut reads = Vec::new();
        let batches = import(&mut show, profile(), |name| {
            reads.push(name.to_owned());
            Ok((name == "housing.obj").then(|| b"v 0 0 0\nv 2 0 0\nv 0 2 0\nf 1 2 3".to_vec()))
        })
        .unwrap();
        assert_eq!(reads, ["housing.glb", "housing.3ds", "housing.obj"]);
        assert_eq!(batches.len(), 2);
        assert_eq!((batches[0].0, batches[1].0), (1, 2));
        let a = &batches[0].1;
        let b = &batches[1].1;
        assert_eq!(a.0.len(), 3);
        assert_eq!(&a.0[1][..3], &[2., -1., 0.]);
        assert!((b.0[1][0] - 10.).abs() < 1e-5);
        assert!((b.0[1][2] + 2.).abs() < 1e-5);
        assert!((b.0[1][3] - 1.).abs() < 1e-5);
        assert_eq!(&b.0[1][6..], &[0.08, 0.09, 0.105, 0.]);
        assert_eq!(show.patch.fixtures[0].geometries[1].name, "Body");
        assert_eq!(show.patch.fixtures[0].profile_source_path, "untrusted.gdtf");
        assert_eq!(show.patch.fixtures[2..], before.fixtures[2..]);
    }

    #[test]
    fn mismatch_or_missing_mesh_keeps_the_entire_show() {
        let mut show = patch();
        let before = show.patch.clone();
        let mut wrong = profile();
        wrong.name = "Spot Pro".into();
        assert!(import(&mut show, wrong, |_| panic!("no matching fixture")).is_err());
        assert!(import(&mut show, profile(), |_| Ok(None)).is_err());
        assert_eq!(show.patch, before);
    }

    #[test]
    fn primitive_only_profile_needs_no_external_files() {
        let mut desc = profile();
        let body = &mut desc.geometries[1];
        body.model_file = None;
        body.model_primitive = Some("Cube".into());
        body.model_dimensions = Some(protocol::Vec3 {
            x: 1.,
            y: 1.,
            z: 1.,
        });
        let batches = import(&mut patch(), desc, |_| panic!("unexpected read")).unwrap();
        let (_, batch) = &batches[0];
        assert_eq!(batch.0.len(), 36);
    }

    #[test]
    fn linked_axes_tag_descendants_and_mount_both_pivots() {
        let model = gdtf::parse_description_xml("memory://axes",
            r#"<FixtureType>
                <Models><Model Name="Block" PrimitiveType="Cube" Length="1" Width="1" Height="1"/></Models>
                <Geometries>
                  <Geometry Name="Base" Model="Block" Position="{0,0,1,1}{0,1,0,0}{-1,0,0,0}{0,0,0,1}">
                    <Axis Name="Yoke" Model="Block" Position="{1,0,0,0}{0,1,0,2}{0,0,1,0}{0,0,0,1}">
                      <Geometry Name="Arm" Model="Block">
                        <Axis Name="Head" Model="Block" Position="{1,0,0,0}{0,1,0,0}{0,0,1,3}{0,0,0,1}">
                          <Beam Name="Lens" Model="Block"/>
                        </Axis>
                      </Geometry>
                    </Axis>
                  </Geometry>
                </Geometries>
                <DMXModes><DMXMode Name="Full"><DMXChannels>
                  <DMXChannel Attribute="Pan" Geometry="Yoke" Offset="1"/>
                  <DMXChannel Attribute="Tilt" Geometry="Head" Offset="2"/>
                </DMXChannels></DMXMode></DMXModes>
            </FixtureType>"#,
        ).unwrap();
        let mut desc = profile();
        desc.geometries = model.geometries;
        let mut show = patch();
        show.patch.fixtures[0].controls.clear();
        show.patch.fixtures[1].controls = model.dmx_modes[0].controls.clone();
        let batches = import(&mut show, desc, |_| panic!("unexpected read")).unwrap();
        let (_, fixed) = &batches[0];
        let (_, moving) = &batches[1];
        assert!(fixed.0.iter().all(|v| v[9] == 0.));
        assert_eq!(moving.0.len(), 5 * 36);
        for (part, expected) in moving.0.chunks_exact(36).zip([0., -1., -1., -2., -2.]) {
            assert!(part.iter().all(|v| v[9] == expected));
        }
        let f = &mut show.patch.fixtures[1];
        let pivots = joints(f).unwrap();
        for (actual, expected) in [(pivots.pan, [10., 2., -1.]), (pivots.tilt, [10., 2., -4.])] {
            assert!(actual
                .into_iter()
                .zip(expected)
                .all(|(a, e)| (a - e).abs() < 1e-5));
        }
        f.controls.push(f.controls[0].clone());
        assert!(joints(f).is_none());
        f.controls.pop();
        f.geometries[3].parent = Some("Base".into());
        assert!(joints(f).is_none());
        f.geometries[3].parent = Some("Arm".into());
        f.geometries[1].parent = Some("Head".into());
        assert!(joints(f).is_none());
    }

    #[test]
    fn glb_and_3ds_triangles_use_the_same_mounting_transform() {
        let positions: Vec<_> = [0_f32, 0., 0., 2., 0., 0., 0., 2., 0.]
            .into_iter()
            .flat_map(f32::to_le_bytes)
            .collect();
        let mut json = br#"{"asset":{"version":"2.0"},"buffers":[{"byteLength":36}],
            "bufferViews":[{"buffer":0,"byteLength":36}],
            "accessors":[{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3"}],
            "meshes":[{"primitives":[{"attributes":{"POSITION":0}}]}]}"#
            .to_vec();
        json.resize(json.len().next_multiple_of(4), b' ');
        let mut glb = b"glTF".to_vec();
        glb.extend(2_u32.to_le_bytes());
        glb.extend(((28 + json.len() + positions.len()) as u32).to_le_bytes());
        glb.extend((json.len() as u32).to_le_bytes());
        glb.extend(b"JSON");
        glb.extend(json);
        glb.extend(36_u32.to_le_bytes());
        glb.extend(b"BIN\0");
        glb.extend(&positions);

        let mut three_ds = vec![0x00, 0x41, 66, 0, 0, 0, 0x10, 0x41, 44, 0, 0, 0, 3, 0];
        three_ds.extend(positions);
        three_ds.extend([0x20, 0x41, 16, 0, 0, 0, 1, 0, 0, 0, 1, 0, 2, 0, 0, 0]);
        for (name, bytes) in [("models/gltf/body.glb", glb), ("Body.3DS", three_ds)] {
            let mut desc = profile();
            desc.geometries[1].model_file = Some(name.into());
            let batches = import(&mut patch(), desc, |file| {
                assert_eq!(file, name);
                Ok(Some(bytes.clone()))
            })
            .unwrap();
            let (_, batch) = &batches[0];
            assert_eq!(batch.0.len(), 3);
            assert_eq!(&batch.0[1][..3], &[2., -1., 0.]);
        }
    }

    #[test]
    fn rejects_excessive_expansion_before_mesh_allocation() {
        let json = br#"{"accessors":[{"count":9999999999}],"bufferViews":[],
            "meshes":[{"primitives":[{"attributes":{"POSITION":0}}]}]}"#;
        let mut glb = vec![0; 12];
        glb.extend((json.len() as u32).to_le_bytes());
        glb.extend(b"JSON");
        glb.extend(json);
        assert_eq!(check_glb(&glb), Err(TOO_LARGE));
        let mut budget = 2;
        assert_eq!(
            check_3ds(&[0x20, 0x41, 8, 0, 0, 0, 1, 0], 0, &mut budget),
            Err(TOO_LARGE)
        );
    }
}
