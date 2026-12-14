//! Engine settings that can be changed without recompiling (D16): in code,
//! and from GUIs, lichess-bot or match tools through UCI `setoption`.

/// The largest `Seed` a GUI can set. UCI `spin` options are plain integers,
/// and many GUIs store them as 32-bit signed numbers.
pub const MAX_SEED: u64 = i32::MAX as u64;

/// Every setting the engine reads. `Default` is the configuration a GUI
/// gets before it sends any `setoption`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineConfig {
    /// Seed for the random number generator. 0 (the default) means a new
    /// random seed every run; any other value replays the same choices,
    /// which helps to reproduce a game while chasing a bug.
    pub seed: u64,
    /// Alpha-beta pruning in the search (on by default). Turning it off
    /// gives plain negamax: the same moves and scores, many more nodes.
    /// It exists to measure what pruning is worth.
    pub alpha_beta: bool,
}

impl Default for EngineConfig {
    fn default() -> Self {
        Self {
            seed: 0,
            alpha_beta: true,
        }
    }
}

/// Why `setoption` could not change a setting.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OptionError {
    /// The engine has no option with this name.
    NoSuchOption(String),
    /// The option exists, but the value is missing or out of range.
    InvalidValue {
        /// The option's name, as sent.
        name: String,
        /// The rejected value, as sent.
        value: String,
    },
}

impl EngineConfig {
    /// The `option` lines that `uci` prints, one per setting.
    pub fn uci_options() -> Vec<String> {
        vec![
            format!("option name Seed type spin default 0 min 0 max {MAX_SEED}"),
            "option name AlphaBeta type check default true".to_string(),
        ]
    }

    /// Sets the option `name` to `value`, as sent by
    /// `setoption name <name> [value <value>]`. UCI option names are
    /// case-insensitive.
    pub fn set_option(&mut self, name: &str, value: Option<&str>) -> Result<(), OptionError> {
        let invalid = || OptionError::InvalidValue {
            name: name.to_string(),
            value: value.unwrap_or("").to_string(),
        };
        match name.to_ascii_lowercase().as_str() {
            "seed" => {
                let seed: u64 = value.and_then(|v| v.parse().ok()).ok_or_else(invalid)?;
                if seed > MAX_SEED {
                    return Err(invalid());
                }
                self.seed = seed;
                Ok(())
            }
            "alphabeta" => {
                self.alpha_beta = parse_check(value).ok_or_else(invalid)?;
                Ok(())
            }
            _ => Err(OptionError::NoSuchOption(name.to_string())),
        }
    }
}

/// The value of a UCI `check` option: `true` or `false`.
fn parse_check(value: Option<&str>) -> Option<bool> {
    match value? {
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_option_is_an_error() {
        let mut config = EngineConfig::default();
        assert_eq!(
            config.set_option("Hash", Some("16")),
            Err(OptionError::NoSuchOption("Hash".to_string()))
        );
    }

    #[test]
    fn seed_is_set_case_insensitively() {
        let mut config = EngineConfig::default();
        assert_eq!(config.set_option("seed", Some("42")), Ok(()));
        assert_eq!(config.seed, 42);
    }

    #[test]
    fn bad_seed_values_are_rejected() {
        let mut config = EngineConfig::default();
        for value in [None, Some("x"), Some("-1"), Some("2147483648")] {
            assert!(matches!(
                config.set_option("Seed", value),
                Err(OptionError::InvalidValue { .. })
            ));
        }
        assert_eq!(config.seed, 0);
    }

    #[test]
    fn alpha_beta_is_on_by_default_and_can_be_switched_off() {
        let mut config = EngineConfig::default();
        assert!(config.alpha_beta);
        assert_eq!(config.set_option("AlphaBeta", Some("false")), Ok(()));
        assert!(!config.alpha_beta);
        assert!(matches!(
            config.set_option("AlphaBeta", Some("no")),
            Err(OptionError::InvalidValue { .. })
        ));
        assert!(!config.alpha_beta);
    }
}
