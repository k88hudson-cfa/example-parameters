# example-parameters

A minimal [Ixa 2.0](https://crates.io/crates/ixa) crate demonstrating a **custom
parameter loader with per-region overrides**, where each region is an Ixa
**entity** and parameters live in an `EntityMap`. The model is a no-op; the
interesting parts are the loader, the `RegionKind` enum, and
`get_parameters_for_region`.

## Layout

| File | Purpose |
| --- | --- |
| `src/parameters.rs` | The `Parameters` struct: serde derives, `Default`, and `validate`. |
| `src/regions.rs` | `RegionKind` enum, the `Region` entity, the custom loader, and the `RegionsExt` context trait. |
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
and validates the result. Region names are the `RegionKind` variants
(`north`/`south`/`east`/`west`); a region absent from the file resolves to the
base.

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
    "south": { "detection_probability": 0.9, "initial_infections": 1 }
  }
}
```

Both blocks may be partial (omitted fields fall back to the base, then to
`Parameters::default`). `Parameters` is `deny_unknown_fields`, so a misspelled
field is a load error; an unknown region name fails to parse as `RegionKind`.

## API

Regions are identified by the `RegionKind` enum rather than a string, so lookups
are array-indexed, not hashed. Each region is a `Region` entity and its resolved
`Parameters` are stored in an `EntityMap<Region, Parameters>`.

```rust
context.load_regions(Path::new("config/regions.json"))?;
let north = context.get_parameters_for_region(RegionKind::North); // &Parameters
let id = context.region_entity(RegionKind::North);                // EntityId<Region>
let base = context.base_parameters();
```

`RegionKind::iter()`/`COUNT` come from `strum`'s `EnumIter`/`EnumCount` derives.

## Tests

```sh
cargo test
```

Covered: override merging, unconfigured-region fallback, entity tagging,
validation errors (bad field, unknown region, out-of-range, cross-field,
invalid base), null-override semantics, and double-load rejection.
