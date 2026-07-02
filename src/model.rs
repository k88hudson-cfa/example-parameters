use ixa::prelude::*;
use ixa::{Context, IxaError};

use crate::people::{Person, PersonRegion};
use crate::regions::RegionsExt;

// No-op model: print the resolved parameters per region, then show people
// picking up their region's parameters through get_parameters.
pub fn run(context: &mut Context) -> Result<(), IxaError> {
    println!("Base (default) parameters:\n{:#?}", context.base_parameters());

    for (name, id) in context.regions() {
        println!(
            "\nEffective parameters for {name:?} (entity {id:?}):\n{:#?}",
            context.get_parameters_for_region(*id)
        );
    }

    for (name, id) in context.regions().to_vec() {
        let person = context.add_entity(with!(Person, PersonRegion(Some(id))))?;
        println!(
            "\nPerson {person} in {name:?} sees infection_rate = {}",
            context.get_parameters(person).infection_rate
        );
    }

    Ok(())
}
