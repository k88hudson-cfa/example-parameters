use std::path::PathBuf;

use clap::Args;
use ixa::run_with_custom_args;

use example_parameters::model;
use example_parameters::regions::RegionsExt;

/// `--params <path>` on top of the standard Ixa CLI.
#[derive(Args, Debug)]
struct ParamsArgs {
    #[arg(long, default_value = "config/regions.json")]
    params: PathBuf,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    run_with_custom_args(|context, _base, custom: Option<ParamsArgs>| {
        let path = custom
            .map(|c| c.params)
            .unwrap_or_else(|| PathBuf::from("config/regions.json"));
        context.load_regions(&path)?;
        model::run(context)?;
        Ok(())
    })?;
    Ok(())
}
