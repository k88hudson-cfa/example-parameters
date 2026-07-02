use ixa::prelude::*;
use ixa::{Context, IxaError};

use example_parameters::people::{Person, PersonRegion};
use example_parameters::regions::RegionsExt;

const CONFIG: &str = r#"
{
  "default": { "infection_rate": 0.5 },
  "regions": {
    "north": { "infection_rate": 1.2 },
    "south": {}
  }
}
"#;

fn loaded() -> Context {
    let mut ctx = Context::new();
    ctx.load_regions_from_str(CONFIG).unwrap();
    ctx
}

#[test]
fn person_gets_its_regions_parameters() {
    let mut ctx = loaded();
    let north = ctx.region_entity("north").unwrap();
    let south = ctx.region_entity("south").unwrap();

    let p_north = ctx.add_entity(with!(Person, PersonRegion(Some(north)))).unwrap();
    let p_south = ctx.add_entity(with!(Person, PersonRegion(Some(south)))).unwrap();

    assert_eq!(ctx.get_parameters(p_north).infection_rate, 1.2);
    assert_eq!(ctx.get_parameters(p_south).infection_rate, 0.5);
}

// PersonRegion has no default, so a forgotten assignment fails at creation
// rather than at some later parameter lookup.
#[test]
fn person_without_region_property_is_rejected_at_creation() {
    let mut ctx = loaded();
    assert!(matches!(
        ctx.add_entity(with!(Person)),
        Err(IxaError::MissingRequiredInitializationProperties)
    ));
}

#[test]
#[should_panic(expected = "no region assignment")]
fn explicitly_unassigned_person_panics_when_regions_are_defined() {
    let mut ctx = loaded();
    let p = ctx.add_entity(with!(Person, PersonRegion(None))).unwrap();
    let _ = ctx.get_parameters(p);
}

#[test]
#[should_panic(expected = "regions not loaded")]
fn reading_parameters_before_load_regions_panics() {
    let mut ctx = Context::new();
    let p = ctx.add_entity(with!(Person, PersonRegion(None))).unwrap();
    let _ = ctx.get_parameters(p);
}

// A config with a default block but no regions applies its defaults to
// everyone; assignments are not consulted.
#[test]
fn config_without_regions_uses_its_defaults_for_everyone() {
    let mut ctx = Context::new();
    ctx.load_regions_from_str(r#"{ "default": { "infection_rate": 0.25 } }"#)
        .unwrap();
    let p = ctx.add_entity(with!(Person, PersonRegion(None))).unwrap();
    assert_eq!(ctx.get_parameters(p).infection_rate, 0.25);
}

#[test]
fn people_are_queryable_by_region() {
    let mut ctx = loaded();
    let north = ctx.region_entity("north").unwrap();
    let south = ctx.region_entity("south").unwrap();

    for _ in 0..3 {
        ctx.add_entity(with!(Person, PersonRegion(Some(north)))).unwrap();
    }
    ctx.add_entity(with!(Person, PersonRegion(Some(south)))).unwrap();
    ctx.add_entity(with!(Person, PersonRegion(None))).unwrap();

    assert_eq!(ctx.query_entity_count(with!(Person, PersonRegion(Some(north)))), 3);
    assert_eq!(ctx.query_entity_count(with!(Person, PersonRegion(Some(south)))), 1);
    assert_eq!(ctx.query_entity_count(with!(Person, PersonRegion(None))), 1);
}

#[test]
fn reassigning_a_person_changes_their_parameters() {
    let mut ctx = loaded();
    let north = ctx.region_entity("north").unwrap();
    let south = ctx.region_entity("south").unwrap();

    let p = ctx.add_entity(with!(Person, PersonRegion(Some(north)))).unwrap();
    assert_eq!(ctx.get_parameters(p).infection_rate, 1.2);

    ctx.set_property(p, PersonRegion(Some(south)));
    assert_eq!(ctx.get_parameters(p).infection_rate, 0.5);
}
