//! A minimal [`Person`] entity assigned to a region via a required `Copy`
//! property: every person must be created with an explicit [`PersonRegion`],
//! so a forgotten assignment fails at `add_entity` rather than mid-run.
//! `PersonRegion(None)` is only valid for configs that define no regions,
//! where everyone gets the base parameters; if regions are defined,
//! `get_parameters` panics on an unassigned person.

use ixa::prelude::*;

use crate::regions::{RegionId, Regional};

define_entity!(Person);

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct PersonRegion(pub Option<RegionId>);
impl_property!(PersonRegion, Person);

impl Regional for Person {
    type Assignment = PersonRegion;

    fn region(PersonRegion(id): PersonRegion) -> Option<RegionId> {
        id
    }
}
