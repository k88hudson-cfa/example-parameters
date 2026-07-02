//! Integration coverage for loading the real config files; merge/override
//! semantics are pinned by the unit tests in src/regions.rs.

use std::path::Path;

use ixa::Context;

use example_parameters::regions::RegionsExt;

#[test]
fn loads_regions_and_resolves_overrides() {
    let mut ctx = Context::new();
    ctx.load_regions(Path::new("config/regions.json")).unwrap();

    let base = ctx.base_parameters();
    assert_eq!(base.population, 10_000);
    assert_eq!(base.detection_probability, 0.5);

    let names: Vec<&str> = ctx.regions().iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(names, ["north", "south", "west"]);

    // north overrides infection_rate + population, inherits everything else.
    let north = ctx.get_parameters_for_region(ctx.region_entity("north").unwrap());
    assert_eq!(north.infection_rate, 1.2);
    assert_eq!(north.population, 5_000);
    assert_eq!(north.detection_probability, 0.5);

    // west is declared with no overrides, so it resolves to the base.
    let west = ctx.get_parameters_for_region(ctx.region_entity("west").unwrap());
    assert_eq!(west, ctx.base_parameters());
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
