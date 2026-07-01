use serde::{Deserialize, Serialize};

// `default` lets a config omit any field; `deny_unknown_fields` rejects typos.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Parameters {
    pub population: usize,
    pub initial_infections: usize,
    pub infection_rate: f64,
    pub infectious_period: f64,
    /// Surveillance: probability an infection is detected/reported.
    pub detection_probability: f64,
    pub seed: u64,
    pub max_time: f64,
}

impl Default for Parameters {
    fn default() -> Self {
        Self {
            population: 10_000,
            initial_infections: 5,
            infection_rate: 0.5,
            infectious_period: 3.0,
            detection_probability: 0.5,
            seed: 0,
            max_time: 100.0,
        }
    }
}

impl Parameters {
    pub fn validate(&self) -> Result<(), String> {
        if self.population == 0 {
            return Err("population must be greater than 0".to_string());
        }
        if self.initial_infections > self.population {
            return Err(format!(
                "initial_infections ({}) must not exceed population ({})",
                self.initial_infections, self.population
            ));
        }
        if !self.infection_rate.is_finite() || self.infection_rate < 0.0 {
            return Err(format!(
                "infection_rate must be finite and non-negative, got {}",
                self.infection_rate
            ));
        }
        if !self.infectious_period.is_finite() || self.infectious_period <= 0.0 {
            return Err(format!(
                "infectious_period must be finite and positive, got {}",
                self.infectious_period
            ));
        }
        if !(0.0..=1.0).contains(&self.detection_probability) {
            return Err(format!(
                "detection_probability must be in [0.0, 1.0], got {}",
                self.detection_probability
            ));
        }
        if !self.max_time.is_finite() || self.max_time < 0.0 {
            return Err(format!(
                "max_time must be finite and non-negative, got {}",
                self.max_time
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_is_valid() {
        Parameters::default().validate().unwrap();
    }

    #[test]
    fn partial_config_fills_defaults() {
        let p: Parameters = serde_json::from_str(r#"{ "infection_rate": 0.9 }"#).unwrap();
        assert_eq!(p.infection_rate, 0.9);
        assert_eq!(p.population, Parameters::default().population);
    }

    #[test]
    fn unknown_field_is_rejected() {
        let err = serde_json::from_str::<Parameters>(r#"{ "populaton": 500 }"#);
        assert!(err.is_err(), "typo'd field should fail to deserialize");
    }

    #[test]
    fn rejects_initial_infections_exceeding_population() {
        let p = Parameters {
            population: 10,
            initial_infections: 11,
            ..Parameters::default()
        };
        assert!(p.validate().is_err());
    }

    #[test]
    fn rejects_negative_max_time() {
        let p = Parameters {
            max_time: -1.0,
            ..Parameters::default()
        };
        assert!(p.validate().is_err());
    }
}
