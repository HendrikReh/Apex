//! Check what the loader actually requests against the exported model set and planet shader.

use super::{BUOY, Craft, Grain, GOODS, Harbour, PEBBLES, SCRAP, ShipId};
use crate::galaxy::World;
use std::{collections::BTreeSet, path::Path};

#[test]
fn every_model_has_one_owner_and_one_file() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/models");
    let mut files = BTreeSet::new();
    for entry in dir.read_dir().unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|x| x == "glb") {
            files.insert(path.file_stem().unwrap().to_str().unwrap().to_owned());
        }
    }
    let models = ShipId::ALL.map(|id| id.design().model).into_iter()
        .chain(Harbour::ALL.map(Harbour::file))
        .chain(GOODS.map(|g| g.container))
        .chain(Grain::ALL.into_iter().flat_map(|g| g.files().iter().copied()))
        .chain(Craft::ALL.map(Craft::file))
        .chain([BUOY]).chain(PEBBLES).chain(SCRAP);
    let mut seen = BTreeSet::new();
    for name in models {
        assert!(seen.insert(name), "duplicate model {name}");
        assert!(files.remove(name), "missing model {name}.glb");
    }
    assert!(files.is_empty(), "unmapped models {files:?}");
}

#[test]
fn designs_have_unique_symbols_and_valid_mounts() {
    let mut symbols = BTreeSet::new();
    for (index, id) in ShipId::ALL.into_iter().enumerate() {
        let design = id.design();
        assert_eq!(index, id as usize, "wrong design index for {id:?}");
        let symbol = serde_json::to_string(&id).unwrap();
        assert!(symbols.insert(symbol.clone()), "duplicate ship ID {symbol}");
        assert_eq!(serde_json::from_str::<ShipId>(&symbol).unwrap(), id);
        assert!(design.hull > 0.0 && design.radius > 0.0 && design.reload > 0.0, "{id:?}");
        assert_eq!(design.damage > 0.0, !design.muzzles.is_empty(), "{id:?}");
        assert!(design.muzzles.iter().all(|p| p.is_finite() && p.z < 0.0), "{id:?} muzzle");
        assert!(design.nozzles.iter().all(|(p, r)| p.is_finite() && p.z > 0.0 && *r > 0.0), "{id:?} exhaust");
    }
}

#[test]
fn planet_shader_keeps_the_world_mappings() {
    let source = include_str!("../../assets/shaders/planet.wesl");
    let mut codes = BTreeSet::new();
    for world in World::ALL {
        let key = format!("WORLD_{world:?}").to_uppercase();
        let code = world.shader();
        assert!(codes.insert(code), "duplicate shader code {code} for {world:?}");
        let declaration = format!("const {key}: i32 = {code};");
        assert_eq!(source.matches(&declaration).count(), 1, "expected {declaration}");
        if world == World::Giant {
            assert!(source.contains("default: { return giant(p); }") && source.contains("kind != WORLD_GIANT"));
        } else {
            assert_eq!(source.matches(&format!("case {key}:")).count(), 2, "{key} needs height and ground cases");
        }
    }
    assert_eq!(source.matches("const WORLD_").count(), codes.len(), "unmapped shader world");
}
