# example-parameters

A minimal [Ixa 2.0](https://crates.io/crates/ixa) crate demonstrating a **custom
parameter loader with per-region overrides**, where regions are defined at
runtime by the config file, each region is an Ixa **entity**, and parameters
live in an `EntityMap`. The model is a no-op; the interesting parts are the
loader, the resolve-names-once pattern, and `get_parameters(entity)`.

## Layout

| File | Purpose |
| --- | --- |
| `src/parameters.rs` | The `Parameters` struct: serde derives, `Default`, and `validate`. |
| `src/regions.rs` | The `Region` entity, the custom loader, and the `RegionsExt` context trait. |
| `src/people.rs` | A `Person` entity assigned to a region via a required `PersonRegion` property. |
| `src/model.rs` | A no-op `run(context)` that prints per-region parameters. |
| `src/main.rs` | Entry point using `ixa::run_with_custom_args`, adding a `--params <file>` flag. |
| `config/*.json` | Example regional parameter files. |

## Running

```sh
cargo run                                       # uses config/regions.json
cargo run -- --params config/regions.json
cargo run -- --params config/regions-invalid.json   # fails validation at load
```

## Config format

A base `default` set of parameters plus, per region, a partial set of overrides
for *any* parameter. The loader deep-merges each region's overrides onto the base
and validates the result. Region names are free-form: the keys of the `regions`
object define which regions exist. A region that should just inherit the base is
declared with `{}`; a config with no `regions` block is valid and applies the
base parameters to everyone.

```json
{
  "default": {
    "population": 10000,
    "initial_infections": 5,
    "infection_rate": 0.5,
    "infectious_period": 3.0,
    "detection_probability": 0.5,
    "seed": 0,
    "max_time": 100.0
  },
  "regions": {
    "north": { "infection_rate": 1.2, "population": 5000 },
    "south": { "detection_probability": 0.9, "initial_infections": 1 },
    "west": {}
  }
}
```

Both blocks may be partial (omitted fields fall back to the base, then to
`Parameters::default`). `Parameters` is `deny_unknown_fields`, so a misspelled
field is a load error, and a duplicate region key is rejected. A misspelled
*region name*, however, just defines a different region — there is no fixed
region set to check against — so code that expects specific names must treat a
`None` from `region_entity` as an error.

## API

Region names are resolved to a `RegionId` (an entity id) **once** at setup;
everything after that passes ids around, so hot-path lookups are array-indexed,
not hashed. Each region is a `Region` entity and its resolved `Parameters` are
stored in an `EntityMap<Region, Parameters>`.

```rust
context.load_regions(Path::new("config/regions.json"))?;

let north: RegionId = context.region_entity("north").ok_or("unknown region")?;
let person = context.add_entity(with!(Person, PersonRegion(Some(north))))?;

let params = context.get_parameters(person);          // person's region, or base
let by_id = context.get_parameters_for_region(north); // &Parameters
let pairs = context.regions();                        // &[(String, RegionId)], sorted
let base = context.base_parameters();
```

`get_parameters(entity)` uses the entity's assigned region when the config
defines regions, and the base parameters for everyone when it defines none.

Sharp edges, enforced loudly rather than silently:

- Every accessor panics if called before `load_regions` succeeds.
- `PersonRegion` has no default: creating a person without one is an
  `add_entity` error, and `get_parameters` panics on an explicit
  `PersonRegion(None)` when regions are defined.
- A `RegionId` is only meaningful in the `Context` that loaded it. Never share
  ids across contexts (e.g. replicate runs); re-resolve names per context.
- Loading twice is `IxaError::EntryAlreadyExists`, not a config error.

## Tests

```sh
cargo test
```

Covered: override merging, empty-override and no-regions fallbacks, name
resolution and sorted `(name, id)` pairs, per-person parameter lookup and
region queries, validation errors (bad field, duplicate region, out-of-range,
cross-field, invalid base), null-override semantics, pre-load panics,
creation-time assignment enforcement, and double-load rejection.
