//! Regionalized parameters, backed by Ixa entities. Region names are defined
//! at runtime by the keys of the config file's `regions` object; each is a
//! [`Region`] entity with resolved [`Parameters`] stored in an [`EntityMap`].
//! Resolve a name to a [`RegionId`] once with [`RegionsExt::region_entity`],
//! then pass the id around: per-id lookups are array-indexed, not hashed.
//!
//! A [`RegionId`] is only meaningful in the [`Context`] whose `load_regions`
//! created it. Passing an id into another context resolves to whatever region
//! happens to occupy that slot there. Never share ids across contexts; when
//! running replicates, re-resolve names per context.
//!
//! Region entities must only be created by [`RegionsExt::load_regions`]; an
//! id minted any other way has no parameters and fails at lookup.

use std::collections::hash_map::Entry;
use std::collections::HashMap;
use std::fmt;
use std::path::Path;

use ixa::data_structures::entity_map::EntityMap;
use ixa::prelude::*;
use ixa::{Context, IxaError};
use serde::de::{Error as DeError, MapAccess, Visitor};
use serde::{Deserialize, Deserializer};
use serde_json::Value;

use crate::parameters::Parameters;

define_entity!(Region);

#[derive(Default)]
struct RegionsData {
    loaded: bool,
    base: Parameters,
    // Sorted by name; the single source for name <-> id.
    regions: Vec<(String, RegionId)>,
    params: EntityMap<Region, Parameters>,
}

define_data_plugin!(RegionsPlugin, RegionsData, |_context| RegionsData::default());

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RegionFile {
    #[serde(default)]
    default: Value,
    #[serde(default, deserialize_with = "regions_without_duplicates")]
    regions: HashMap<String, Value>,
}

// serde's HashMap deserializer silently keeps the last duplicate key; region
// configs should be strict, so reject duplicates instead.
fn regions_without_duplicates<'de, D>(deserializer: D) -> Result<HashMap<String, Value>, D::Error>
where
    D: Deserializer<'de>,
{
    struct RegionsVisitor;

    impl<'de> Visitor<'de> for RegionsVisitor {
        type Value = HashMap<String, Value>;

        fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
            f.write_str("a map of region name to parameter overrides")
        }

        fn visit_map<A: MapAccess<'de>>(self, mut access: A) -> Result<Self::Value, A::Error> {
            let mut map = HashMap::with_capacity(access.size_hint().unwrap_or(0));
            while let Some((name, overlay)) = access.next_entry::<String, Value>()? {
                match map.entry(name) {
                    Entry::Occupied(e) => {
                        return Err(A::Error::custom(format!("duplicate region {:?}", e.key())));
                    }
                    Entry::Vacant(v) => {
                        v.insert(overlay);
                    }
                }
            }
            Ok(map)
        }
    }

    deserializer.deserialize_map(RegionsVisitor)
}

// Deep-merge `overlay` onto `base`; a null overlay is a no-op.
fn merge(base: &mut Value, overlay: &Value) {
    match (base, overlay) {
        (Value::Object(b), Value::Object(o)) => {
            for (k, v) in o {
                merge(b.entry(k.clone()).or_insert(Value::Null), v);
            }
        }
        (_, Value::Null) => {}
        (b, o) => *b = o.clone(),
    }
}

fn illegal(name: &str, source: String) -> IxaError {
    IxaError::IllegalGlobalPropertyValue {
        name: name.to_string(),
        source: source.into(),
    }
}

struct Resolved {
    base: Parameters,
    // Sorted by name so load order is deterministic.
    regions: Vec<(String, Parameters)>,
}

fn resolve(s: &str) -> Result<Resolved, IxaError> {
    let file: RegionFile = serde_json::from_str(s)?;

    let mut base_json = serde_json::to_value(Parameters::default())?;
    merge(&mut base_json, &file.default);
    let base: Parameters = serde_json::from_value(base_json.clone())?;
    base.validate().map_err(|e| illegal("default", e))?;

    let mut names: Vec<String> = file.regions.keys().cloned().collect();
    names.sort();

    let mut regions = Vec::with_capacity(names.len());
    for name in names {
        let mut merged = base_json.clone();
        merge(&mut merged, &file.regions[&name]);
        let params: Parameters = serde_json::from_value(merged)?;
        params
            .validate()
            .map_err(|e| illegal(&format!("region {name:?}"), e))?;
        regions.push((name, params));
    }

    Ok(Resolved { base, regions })
}

#[track_caller]
fn loaded_data(context: &Context) -> &RegionsData {
    let data = context.get_data(RegionsPlugin);
    assert!(data.loaded, "regions not loaded; call load_regions first");
    data
}

const NO_PARAMS: &str =
    "region entity has no parameters; RegionIds are only valid in the Context that loaded them";

/// An entity type that can be assigned to a region, letting
/// [`RegionsExt::get_parameters`] resolve its effective parameters.
pub trait Regional: Entity {
    /// The property holding this entity's region assignment.
    type Assignment: Property<Self>;

    /// Extract the assigned region, if any, from the property value.
    fn region(value: Self::Assignment) -> Option<RegionId>;
}

/// All accessors panic if called before a successful
/// [`load_regions`](Self::load_regions): reading parameters from an unloaded
/// context would silently return compile-time defaults instead of the
/// configured values.
pub trait RegionsExt {
    /// # Errors
    /// Bad path, invalid JSON, unknown or duplicate field/region key, a failed
    /// [`Parameters::validate`], or [`IxaError::EntryAlreadyExists`] if
    /// regions were already loaded in this context.
    fn load_regions(&mut self, path: &Path) -> Result<(), IxaError>;

    /// # Errors
    /// See [`load_regions`](Self::load_regions).
    fn load_regions_from_str(&mut self, s: &str) -> Result<(), IxaError>;

    /// Resolve a region name to its entity id. Call once at setup and pass
    /// the [`RegionId`] around; `None` if the name was not in the config.
    ///
    /// Region names are free-form config keys, so a misspelled name in
    /// external data cannot be caught at load time; treat `None` as an error
    /// at the call site rather than skipping the entity.
    fn region_entity(&self, name: &str) -> Option<RegionId>;

    /// Loaded `(name, id)` pairs, sorted by name.
    fn regions(&self) -> &[(String, RegionId)];

    /// Effective parameters for `entity`. When regions were specified in the
    /// loaded config, the entity's assigned region decides; when none were,
    /// everyone gets the base parameters.
    ///
    /// # Panics
    /// If regions are defined but `entity` has no region assignment.
    fn get_parameters<E: Regional>(&self, entity: EntityId<E>) -> &Parameters;

    /// # Panics
    /// If `id` is not a region entity created by this context's `load_regions`.
    fn get_parameters_for_region(&self, id: RegionId) -> &Parameters;

    fn base_parameters(&self) -> &Parameters;
}

impl RegionsExt for Context {
    fn load_regions(&mut self, path: &Path) -> Result<(), IxaError> {
        let text = std::fs::read_to_string(path)?;
        self.load_regions_from_str(&text)
    }

    fn load_regions_from_str(&mut self, s: &str) -> Result<(), IxaError> {
        if self.get_data(RegionsPlugin).loaded {
            return Err(IxaError::EntryAlreadyExists);
        }
        // Validate before touching the context, so a bad config leaves no entities.
        let resolved = resolve(s)?;

        let mut ids = Vec::with_capacity(resolved.regions.len());
        for _ in 0..resolved.regions.len() {
            ids.push(self.add_entity(with!(Region))?);
        }

        let data = self.get_data_mut(RegionsPlugin);
        data.base = resolved.base;
        for ((name, params), id) in resolved.regions.into_iter().zip(ids) {
            data.params.insert(id, params);
            data.regions.push((name, id));
        }
        data.loaded = true;
        Ok(())
    }

    #[inline]
    fn region_entity(&self, name: &str) -> Option<RegionId> {
        let regions = &loaded_data(self).regions;
        regions
            .binary_search_by(|(n, _)| n.as_str().cmp(name))
            .ok()
            .map(|i| regions[i].1)
    }

    #[inline]
    fn regions(&self) -> &[(String, RegionId)] {
        &loaded_data(self).regions
    }

    #[inline]
    fn get_parameters<E: Regional>(&self, entity: EntityId<E>) -> &Parameters {
        let data = loaded_data(self);
        if data.regions.is_empty() {
            return &data.base;
        }
        let region = E::region(self.get_property::<E, E::Assignment>(entity))
            .expect("regions are defined, but this entity has no region assignment");
        data.params.get(region).expect(NO_PARAMS)
    }

    #[inline]
    fn get_parameters_for_region(&self, id: RegionId) -> &Parameters {
        loaded_data(self).params.get(id).expect(NO_PARAMS)
    }

    #[inline]
    fn base_parameters(&self) -> &Parameters {
        &loaded_data(self).base
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CONFIG: &str = r#"
    {
      "default": { "infection_rate": 0.5, "detection_probability": 0.5 },
      "regions": {
        "north": { "infection_rate": 1.2, "population": 5000 },
        "south": { "detection_probability": 0.9, "initial_infections": 1 },
        "east": {}
      }
    }
    "#;

    fn loaded() -> Context {
        let mut ctx = Context::new();
        ctx.load_regions_from_str(CONFIG).unwrap();
        ctx
    }

    fn params<'a>(ctx: &'a Context, name: &str) -> &'a Parameters {
        ctx.get_parameters_for_region(ctx.region_entity(name).unwrap())
    }

    #[test]
    fn region_overrides_merge_onto_default() {
        let ctx = loaded();

        let north = params(&ctx, "north");
        assert_eq!(north.infection_rate, 1.2);
        assert_eq!(north.population, 5000);
        assert_eq!(north.detection_probability, 0.5);
        assert_eq!(north.infectious_period, Parameters::default().infectious_period);

        let south = params(&ctx, "south");
        assert_eq!(south.detection_probability, 0.9);
        assert_eq!(south.initial_infections, 1);
        assert_eq!(south.infection_rate, 0.5);
    }

    #[test]
    fn region_with_empty_override_gets_base() {
        let ctx = loaded();
        let east = params(&ctx, "east");
        assert_eq!(east, ctx.base_parameters());
        assert_eq!(east.infection_rate, 0.5);
    }

    #[test]
    fn names_come_from_the_config() {
        let mut ctx = Context::new();
        ctx.load_regions_from_str(r#"{ "regions": { "atlantis": { "population": 5000 } } }"#)
            .unwrap();
        assert_eq!(params(&ctx, "atlantis").population, 5000);
    }

    #[test]
    fn unknown_name_resolves_to_none() {
        let ctx = loaded();
        assert!(ctx.region_entity("atlantis").is_none());
    }

    #[test]
    fn regions_are_sorted_and_map_back_to_their_ids() {
        let ctx = loaded();
        let names: Vec<&str> = ctx.regions().iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names, ["east", "north", "south"]);
        for (name, id) in ctx.regions() {
            assert_eq!(ctx.region_entity(name), Some(*id));
        }
    }

    #[test]
    fn every_region_has_a_distinct_entity() {
        let ctx = loaded();
        let ids: std::collections::HashSet<RegionId> =
            ctx.regions().iter().map(|(_, id)| *id).collect();
        assert_eq!(ids.len(), 3);
    }

    #[test]
    fn typo_in_override_is_rejected() {
        let mut ctx = Context::new();
        let bad = r#"{ "regions": { "north": { "populaton": 5000 } } }"#;
        assert!(ctx.load_regions_from_str(bad).is_err());
    }

    #[test]
    fn duplicate_region_key_is_rejected() {
        let mut ctx = Context::new();
        let bad = r#"{ "regions": { "north": { "infection_rate": 1.2 }, "north": {} } }"#;
        let err = ctx.load_regions_from_str(bad).unwrap_err();
        assert!(err.to_string().contains("duplicate region"), "got: {err}");
    }

    #[test]
    fn out_of_range_region_value_is_rejected() {
        let mut ctx = Context::new();
        let bad = r#"{ "regions": { "north": { "detection_probability": 1.5 } } }"#;
        let err = ctx.load_regions_from_str(bad).unwrap_err();
        assert!(matches!(err, IxaError::IllegalGlobalPropertyValue { .. }));
    }

    #[test]
    fn invalid_default_block_is_rejected() {
        let mut ctx = Context::new();
        let bad = r#"{ "default": { "population": 0 } }"#;
        assert!(ctx.load_regions_from_str(bad).is_err());
    }

    // A region override can make a per-region cross-field invariant fail even
    // when the base is valid (population dropping below initial_infections).
    #[test]
    fn override_violating_cross_field_invariant_is_rejected() {
        let mut ctx = Context::new();
        let bad = r#"{ "regions": { "north": { "population": 3 } } }"#;
        let err = ctx.load_regions_from_str(bad).unwrap_err();
        assert!(matches!(err, IxaError::IllegalGlobalPropertyValue { .. }));
    }

    #[test]
    fn double_load_is_rejected() {
        let mut ctx = loaded();
        assert!(matches!(
            ctx.load_regions_from_str(CONFIG),
            Err(IxaError::EntryAlreadyExists)
        ));
    }

    #[test]
    #[should_panic(expected = "regions not loaded")]
    fn reading_parameters_before_load_panics() {
        let ctx = Context::new();
        let _ = ctx.base_parameters();
    }

    #[test]
    #[should_panic(expected = "regions not loaded")]
    fn resolving_a_name_before_load_panics() {
        let ctx = Context::new();
        let _ = ctx.region_entity("north");
    }

    // Zero regions is valid (base only), and still blocks a reload: the
    // loaded flag, not the region count, guards against double loads.
    #[test]
    fn config_with_no_regions_loads_base_only() {
        let mut ctx = Context::new();
        ctx.load_regions_from_str(r#"{ "default": { "infection_rate": 0.25 } }"#)
            .unwrap();
        assert!(ctx.regions().is_empty());
        assert_eq!(ctx.base_parameters().infection_rate, 0.25);
        assert!(matches!(
            ctx.load_regions_from_str("{}"),
            Err(IxaError::EntryAlreadyExists)
        ));
    }

    // A `null` override is a no-op (inherits the base) rather than an error.
    #[test]
    fn null_override_inherits_base() {
        let mut ctx = Context::new();
        ctx.load_regions_from_str(r#"{ "regions": { "north": { "population": null } } }"#)
            .unwrap();
        assert_eq!(
            params(&ctx, "north").population,
            Parameters::default().population
        );
    }
}
