//! Engine settings that can be changed without recompiling (D16): in code,
//! and from GUIs, lichess-bot or match tools through UCI `setoption`.

/// Every setting the engine reads. `Default` is the configuration a GUI
/// gets before it sends any `setoption`.
///
/// It has no fields yet: the first options (such as search toggles, D18)
/// arrive with the search.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EngineConfig {}

/// Why `setoption` could not change a setting.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OptionError {
    /// The engine has no option with this name.
    NoSuchOption(String),
}

impl EngineConfig {
    /// Sets the option `name` to `value`, as sent by
    /// `setoption name <name> [value <value>]`. UCI option names are
    /// case-insensitive.
    pub fn set_option(&mut self, name: &str, _value: Option<&str>) -> Result<(), OptionError> {
        Err(OptionError::NoSuchOption(name.to_string()))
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
}
