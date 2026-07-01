use ixa::Context;
use strum::IntoEnumIterator;

use crate::regions::{RegionKind, RegionsExt};

// No-op model: just print the resolved parameters per region.
pub fn run(context: &mut Context) {
    println!("Base (default) parameters:\n{:#?}", context.base_parameters());

    for kind in RegionKind::iter() {
        println!(
            "\nEffective parameters for {kind:?} (entity {:?}):\n{:#?}",
            context.region_entity(kind),
            context.get_parameters_for_region(kind)
        );
    }
}
