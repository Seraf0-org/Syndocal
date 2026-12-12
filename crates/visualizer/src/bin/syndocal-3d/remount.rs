//! Carry explicitly loaded world-space meshes across edits to the same show.
use crate::{
    geometry::{add, mul, sub, unit, vec3, Batch, V},
    profile::mounting,
    show::Show,
};
use protocol::PatchedFixtureSummary as Fixture;
use std::collections::HashMap;

fn compatible(old: &Fixture, new: &Fixture) -> bool {
    let same = |a: &str, b: &str| a.trim().eq_ignore_ascii_case(b.trim());
    same(&old.manufacturer, &new.manufacturer)
        && same(&old.profile_name, &new.profile_name)
        && same(&old.mode_name, &new.mode_name)
}

// Compose the new mounting with the transpose (inverse) of the old one.
// Each mounting uses the same pitch/yaw/roll order as the import path.
fn rotation(old: &Fixture, new: &Fixture) -> impl Fn(V) -> V {
    let axes = [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]].map(mounting(old));
    let mount = mounting(new);
    let [x, y, z] = [0, 1, 2].map(|i| mount(axes.map(|axis| axis[i])));
    move |[a, b, c]| add(add(mul(x, a), mul(y, b)), mul(z, c))
}

fn move_mesh(mesh: &mut Batch, old: &Fixture, new: &Fixture) -> bool {
    let from = vec3(old.position);
    let to = vec3(new.position);
    let delta = sub(to, from);
    let rotate = (old.rotation != new.rotation).then(|| rotation(old, new));
    for v in &mut mesh.0 {
        let p = [v[0], v[1], v[2]];
        let moved = if let Some(turn) = &rotate {
            let n = unit(turn([v[3], v[4], v[5]]));
            v[3..6].copy_from_slice(&n);
            add(to, turn(sub(p, from)))
        } else {
            add(p, delta)
        };
        // Apply the same world-space limit as the importer. A failed mesh
        // is discarded and the incoming fixture keeps its own geometry.
        if moved.iter().any(|x| !x.is_finite() || x.abs() > 1_000_000.) {
            return false;
        }
        v[..3].copy_from_slice(&moved);
    }
    true
}

/// Returns true when the renderer must replace its uploaded model data.
pub fn retain(models: &mut HashMap<u64, Batch>, before: &Show, after: &mut Show) -> bool {
    if models.is_empty() {
        return false;
    }
    // Live updates usually leave both fixture order and mounting untouched.
    // In that case skip the reverse lookup table and all vertex processing.
    let indices = (before.source_ids != after.source_ids).then(|| {
        after
            .source_ids
            .iter()
            .enumerate()
            .map(|(i, &source)| (source, i))
            .collect::<HashMap<_, _>>()
    });
    let destination = |id: u64| {
        let i = usize::try_from(id.checked_sub(1)?).ok()?;
        let source = before.source_ids.get(i)?;
        let j = match &indices {
            Some(map) => *map.get(source)?,
            None => i,
        };
        Some((before.patch.fixtures.get(i)?, j))
    };

    let initial_count = models.len();
    let mut moved = false;
    let mut rekey = Vec::new();
    models.retain(|&id, mesh| {
        let Some((old, j)) = destination(id) else {
            return false;
        };
        let Some(new) = after.patch.fixtures.get_mut(j) else {
            return false;
        };
        if !compatible(old, new) {
            return false;
        }
        if old.position != new.position || old.rotation != new.rotation {
            moved = true;
            if !move_mesh(mesh, old, new) {
                return false;
            }
        }
        if new.geometries != old.geometries {
            new.geometries.clone_from(&old.geometries);
        }
        if new.id != id {
            rekey.push((new.id, std::mem::take(mesh)));
            return false;
        }
        true
    });
    // A swap must vacate both previous slots before inserting either batch.
    let changed = moved || models.len() != initial_count;
    models.extend(rekey);
    changed
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::vertex;
    use protocol::{Rotation3, Vec3};

    fn sample() -> Show {
        let mut show = Show::demo();
        show.patch.fixtures.truncate(4);
        show.source_ids = vec![u64::MAX - 1, 27, 800, 91];
        for (i, f) in show.patch.fixtures.iter_mut().enumerate() {
            f.geometries[0].name = format!("Imported {i}");
        }
        show
    }

    fn batch(f: &Fixture, tag: f32) -> Batch {
        let rotate = mounting(f);
        let p = add(vec3(f.position), rotate([1., -2., 0.6]));
        Batch(vec![vertex(
            p,
            rotate([0., 0.6, 0.8]),
            [0.1, 0.2, 0.3],
            tag,
        )])
    }

    #[test]
    fn live_dmx_changes_restore_geometry_without_uploading_vertices() {
        let old = sample();
        let mut new = old.clone();
        let f = &mut new.patch.fixtures[0];
        f.address = 123;
        f.label = "Renamed".into();
        f.profile_source_path.clear();
        f.geometries.clear();
        let mut models = HashMap::from([(1, batch(&old.patch.fixtures[0], -2.))]);
        let original = models[&1].0.as_ptr();
        assert!(!retain(&mut models, &old, &mut new));
        assert_eq!(original, models[&1].0.as_ptr());
        assert_eq!(
            new.patch.fixtures[0].geometries,
            old.patch.fixtures[0].geometries
        );
        assert_eq!(new.patch.fixtures[0].address, 123);
    }

    #[test]
    fn swap_dense_ids_moves_each_mesh_to_its_new_mount_in_place() {
        let mut old = sample();
        old.patch.fixtures[0].rotation = Rotation3 {
            pitch: 30.,
            yaw: -17.,
            roll: 54.,
        };
        let mut new = old.clone();
        new.source_ids.swap(0, 1);
        new.patch.fixtures.swap(0, 1);
        for (i, f) in new.patch.fixtures.iter_mut().enumerate() {
            f.id = i as u64 + 1;
            f.geometries.clear();
        }
        new.patch.fixtures[0].position.y += 2.;
        new.patch.fixtures[1].rotation = Rotation3 {
            pitch: -85.,
            yaw: 63.,
            roll: -33.,
        };
        new.patch.fixtures[1].position = Vec3 {
            x: 2.,
            y: 3.,
            z: 4.,
        };
        let mut models = HashMap::from([
            (1, batch(&old.patch.fixtures[0], -2.)),
            (2, batch(&old.patch.fixtures[1], 0.)),
        ]);
        let original = models[&1].0.as_ptr();
        assert!(retain(&mut models, &old, &mut new));
        assert_eq!(original, models[&2].0.as_ptr());
        for (i, tag) in [(0, 0.), (1, -2.)] {
            let f = &new.patch.fixtures[i];
            assert_eq!(f.geometries, old.patch.fixtures[1 - i].geometries);
            let expected = batch(f, tag).0[0];
            let actual = models[&f.id].0[0];
            assert!(actual[..6]
                .iter()
                .zip(&expected[..6])
                .all(|(a, b)| (a - b).abs() < 1e-5));
            assert_eq!(&actual[6..], &expected[6..]);
        }
    }

    #[test]
    fn removed_or_incompatible_imports_do_not_override_the_incoming_patch() {
        let old = sample();
        let mut new = old.clone();
        new.source_ids.pop();
        new.patch.fixtures.pop();
        new.patch.fixtures[0].manufacturer.push('!');
        new.patch.fixtures[1].profile_name.push('!');
        new.patch.fixtures[2].mode_name.push('!');
        for f in &mut new.patch.fixtures {
            f.geometries.clear();
        }
        let mut models = old
            .patch
            .fixtures
            .iter()
            .map(|f| (f.id, batch(f, 0.)))
            .collect();
        assert!(retain(&mut models, &old, &mut new));
        assert!(models.is_empty());
        assert!(new.patch.fixtures.iter().all(|f| f.geometries.is_empty()));
    }
}
