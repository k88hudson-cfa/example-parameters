//! Regionalized parameters, backed by Ixa entities. Regions are the fixed
//! [`RegionKind`] enum; each is a [`Region`] entity with resolved [`Parameters`]
//! stored in an [`EntityMap`], so lookups are array-indexed, not hashed.

use std::collections::HashMap;
use std::path::Path;

use ixa::data_structures::entity_map::EntityMap;
use ixa::prelude::*;
use ixa::{Context, IxaError};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use strum::{EnumCount, EnumIter, IntoEnumIterator};

use crate::parameters::Parameters;

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, EnumCount, EnumIter)]
#[serde(rename_all = "snake_case")]
pub enum RegionKind {
    North,
    South,
    East,
    West,
}

impl RegionKind {
    #[inline]
    pub fn index(self) -> usize {
        self as usize
    }
}

define_entity!(Region);

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct RegionKindProp(pub RegionKind);
impl_property!(RegionKindProp, Region);

#[derive(Default)]
struct RegionsData {
    base: Parameters,
    region_ids: Vec<RegionId>,
    params: EntityMap<Region, Parameters>,
}

define_data_plugin!(RegionsPlugin, RegionsData, |_context| RegionsData::default());

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RegionFile {
    #[serde(default)]
    default: Value,
    #[serde(default)]
    regions: HashMap<RegionKind, Value>,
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
    per_kind: Vec<Parameters>,
}

fn resolve(s: &str) -> Result<Resolved, IxaError> {
    let file: RegionFile = serde_json::from_str(s)?;

    let mut base_json = serde_json::to_value(Parameters::default())?;
    merge(&mut base_json, &file.default);
    let base: Parameters = serde_json::from_value(base_json.clone())?;
    base.validate().map_err(|e| illegal("default", e))?;

    let mut per_kind = Vec::with_capacity(RegionKind::COUNT);
    for kind in RegionKind::iter() {
        let mut merged = base_json.clone();
        if let Some(overlay) = file.regions.get(&kind) {
            merge(&mut merged, overlay);
        }
        let params: Parameters = serde_json::from_value(merged)?;
        params
            .validate()
            .map_err(|e| illegal(&format!("region {kind:?}"), e))?;
        per_kind.push(params);
    }

    Ok(Resolved { base, per_kind })
}

pub trait RegionsExt {
    /// # Errors
    /// Bad path, invalid JSON, unknown region/field, or a failed
    /// [`Parameters::validate`].
    fn load_regions(&mut self, path: &Path) -> Result<(), IxaError>;

    /// # Errors
    /// See [`load_regions`](Self::load_regions).
    fn load_regions_from_str(&mut self, s: &str) -> Result<(), IxaError>;

    fn region_entity(&self, kind: RegionKind) -> RegionId;
    fn get_parameters_for_region(&self, kind: RegionKind) -> &Parameters;
    fn base_parameters(&self) -> &Parameters;
}

impl RegionsExt for Context {
    fn load_regions(&mut self, path: &Path) -> Result<(), IxaError> {
        let text = std::fs::read_to_string(path)?;
        self.load_regions_from_str(&text)
    }

    fn load_regions_from_str(&mut self, s: &str) -> Result<(), IxaError> {
        if !self.get_data(RegionsPlugin).region_ids.is_empty() {
            return Err(IxaError::EntryAlreadyExists);
        }
        // Validate before touching the context, so a bad config leaves no entities.
        let resolved = resolve(s)?;

        let mut region_ids = Vec::with_capacity(RegionKind::COUNT);
        for kind in RegionKind::iter() {
            let id = self.add_entity(with!(Region, RegionKindProp(kind)))?;
            region_ids.push(id);
        }

        let data = self.get_data_mut(RegionsPlugin);
        data.base = resolved.base;
        for kind in RegionKind::iter() {
            let idx = kind.index();
            data.params.insert(region_ids[idx], resolved.per_kind[idx].clone());
        }
        data.region_ids = region_ids;
        Ok(())
    }

    fn region_entity(&self, kind: RegionKind) -> RegionId {
        *self
            .get_data(RegionsPlugin)
            .region_ids
            .get(kind.index())
            .expect("regions not loaded")
    }

    fn get_parameters_for_region(&self, kind: RegionKind) -> &Parameters {
        let data = self.get_data(RegionsPlugin);
        let id = *data.region_ids.get(kind.index()).expect("regions not loaded");
        data.params.get(id).expect("region entity has no parameters")
    }

    fn base_parameters(&self) -> &Parameters {
        &self.get_data(RegionsPlugin).base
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
        "south": { "detection_probability": 0.9, "initial_infections": 1 }
      }
    }
    "#;

    fn loaded() -> Context {
        let mut ctx = Context::new();
        ctx.load_regions_from_str(CONFIG).unwrap();
        ctx
    }

    #[test]
    fn region_overrides_merge_onto_default() {
        let ctx = loaded();

        let north = ctx.get_parameters_for_region(RegionKind::North);
        assert_eq!(north.infection_rate, 1.2);
        assert_eq!(north.population, 5000);
        assert_eq!(north.detection_probability, 0.5);
        assert_eq!(north.infectious_period, Parameters::default().infectious_period);

        let south = ctx.get_parameters_for_region(RegionKind::South);
        assert_eq!(south.detection_probability, 0.9);
        assert_eq!(south.initial_infections, 1);
        assert_eq!(south.infection_rate, 0.5);
    }

    #[test]
    fn region_without_override_gets_base() {
        let ctx = loaded();
        let east = ctx.get_parameters_for_region(RegionKind::East);
        assert_eq!(east, ctx.base_parameters());
        assert_eq!(east.infection_rate, 0.5);
    }

    #[test]
    fn entity_is_tagged_with_its_kind() {
        let ctx = loaded();
        let id = ctx.region_entity(RegionKind::South);
        let RegionKindProp(kind) = ctx.get_property(id);
        assert_eq!(kind, RegionKind::South);
    }

    #[test]
    fn every_kind_has_a_distinct_entity() {
        let ctx = loaded();
        let ids: Vec<RegionId> = RegionKind::iter().map(|k| ctx.region_entity(k)).collect();
        let unique: std::collections::HashSet<_> = ids.iter().collect();
        assert_eq!(unique.len(), RegionKind::COUNT);
    }

    #[test]
    fn typo_in_override_is_rejected() {
        let mut ctx = Context::new();
        let bad = r#"{ "regions": { "north": { "populaton": 5000 } } }"#;
        assert!(ctx.load_regions_from_str(bad).is_err());
    }

    #[test]
    fn unknown_region_name_is_rejected() {
        let mut ctx = Context::new();
        let bad = r#"{ "regions": { "atlantis": { "population": 5000 } } }"#;
        assert!(ctx.load_regions_from_str(bad).is_err());
    }

    #[test]
    fn out_of_range_region_value_is_rejected() {
        let mut ctx = Context::new();
        let bad = r#"{ "regions": { "north": { "detection_probability": 1.5 } } }"#;
        let err = ctx.load_regions_from_str(bad).unwrap_err();
        assert!(matches!(err, IxaError::IllegalGlobalPropertyValue { .. }));
    }

    // `index()` must match iteration order and be dense in 0..COUNT, since we
    // index `region_ids`/`per_kind` by it. Guards against a future explicit or
    // non-contiguous discriminant.
    #[test]
    fn index_matches_iteration_order_and_is_dense() {
        for (i, kind) in RegionKind::iter().enumerate() {
            assert_eq!(kind.index(), i);
        }
        assert_eq!(RegionKind::iter().count(), RegionKind::COUNT);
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

    // A `null` override is a no-op (inherits the base) rather than an error.
    #[test]
    fn null_override_inherits_base() {
        let mut ctx = Context::new();
        ctx.load_regions_from_str(r#"{ "regions": { "north": { "population": null } } }"#)
            .unwrap();
        assert_eq!(
            ctx.get_parameters_for_region(RegionKind::North).population,
            Parameters::default().population
        );
    }
}
