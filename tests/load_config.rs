use std::path::Path;

use ixa::Context;
use ixa::prelude::*;
use strum::IntoEnumIterator;

use example_parameters::parameters::Parameters;
use example_parameters::regions::{RegionKind, RegionKindProp, RegionsExt};

fn loaded() -> Context {
    let mut ctx = Context::new();
    ctx.load_regions(Path::new("config/regions.json")).unwrap();
    ctx
}

#[test]
fn loads_regions_and_resolves_overrides() {
    let ctx = loaded();

    let base = ctx.base_parameters();
    assert_eq!(base.population, 10_000);
    assert_eq!(base.detection_probability, 0.5);

    // north overrides infection_rate + population, inherits everything else.
    let north = ctx.get_parameters_for_region(RegionKind::North);
    assert_eq!(north.infection_rate, 1.2);
    assert_eq!(north.population, 5_000);
    assert_eq!(north.detection_probability, 0.5);
    assert_eq!(north.infectious_period, base.infectious_period);

    // south overrides only surveillance + seeding.
    let south = ctx.get_parameters_for_region(RegionKind::South);
    assert_eq!(south.detection_probability, 0.9);
    assert_eq!(south.initial_infections, 1);
    assert_eq!(south.infection_rate, base.infection_rate);
}

#[test]
fn unconfigured_region_gets_base() {
    let ctx = loaded();
    // west is not in the config file, so it resolves to the base defaults.
    assert_eq!(
        ctx.get_parameters_for_region(RegionKind::West),
        ctx.base_parameters()
    );
    assert_eq!(
        ctx.get_parameters_for_region(RegionKind::West).max_time,
        Parameters::default().max_time
    );
}

#[test]
fn regions_are_entities_tagged_with_their_kind() {
    let ctx = loaded();
    for kind in RegionKind::iter() {
        let id = ctx.region_entity(kind);
        let RegionKindProp(tagged) = ctx.get_property(id);
        assert_eq!(tagged, kind);
    }
}

#[test]
fn invalid_config_is_rejected() {
    let mut ctx = Context::new();
    match ctx.load_regions(Path::new("config/regions-invalid.json")) {
        Err(ixa::IxaError::IllegalGlobalPropertyValue { .. }) => {}
        Err(other) => panic!("expected a validation error, got {other:?}"),
        Ok(()) => panic!("invalid config unexpectedly loaded"),
    }
}
