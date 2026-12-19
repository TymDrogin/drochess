//! Engine settings that can be changed without recompiling (D16): in code,
//! and from GUIs, lichess-bot or match tools through UCI `setoption`.

/// The largest `Seed` a GUI can set. UCI `spin` options are plain integers,
/// and many GUIs store them as 32-bit signed numbers.
pub const MAX_SEED: u64 = i32::MAX as u64;

/// The largest transposition table a GUI can ask for, in megabytes.
pub const MAX_HASH_MEGABYTES: usize = 1024;

/// The transposition table's size when no `setoption` changes it, in megabytes.
pub const DEFAULT_HASH_MEGABYTES: usize = 16;

/// The largest `Move Overhead` a GUI can set, in milliseconds.
pub const MAX_MOVE_OVERHEAD_MS: u64 = 5000;

/// `Move Overhead` when no `setoption` changes it, in milliseconds.
pub const DEFAULT_MOVE_OVERHEAD_MS: u64 = 50;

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
    /// Quiescence search (`Quiescence`, D35; on by default): at the end of
    /// each line the search goes on through the captures until the position
    /// is quiet, instead of scoring it in the middle of an exchange. Off
    /// scores the position as soon as the depth is reached.
    pub quiescence: bool,
    /// Piece-square tables in the evaluation (`PieceSquareTables`, D36; on
    /// by default): each piece gets a bonus or penalty for its square, on
    /// top of its material value. Off counts material only.
    pub piece_square_tables: bool,
    /// Null-move pruning in the search (`NullMove`, roadmap S6 step 1; on
    /// by default): when the side to move is so far ahead that even passing
    /// its turn still beats the opponent's best alternative in a shallower
    /// search, the position is cut off without searching its moves. Off
    /// searches every such position in full, as before.
    pub null_move: bool,
    /// The transposition table's size in megabytes (`Hash`, D31): 16 by
    /// default, up to [`MAX_HASH_MEGABYTES`]. 0 means no table at all.
    pub hash_megabytes: usize,
    /// Whether the transposition table is kept from one move to the next
    /// (`KeepHash`, D34; on by default). Off wipes it before every `go`, so
    /// each move is searched as if it were the first.
    pub keep_hash: bool,
    /// What the engine plays when several moves share the best score
    /// (`RandomTies`, D34). On (the default): one of them at random, which
    /// `Seed` can make repeatable. Off: the first of them in move-generation
    /// order, with no random choice.
    pub random_ties: bool,
    /// Milliseconds kept back from the clock for each move (`Move
    /// Overhead`, roadmap S4 step 3; 50 by default, up to
    /// [`MAX_MOVE_OVERHEAD_MS`]): the time a move takes to reach the GUI or
    /// server and be recorded, which the engine's own clock doesn't see.
    pub move_overhead_ms: u64,
}

impl Default for EngineConfig {
    fn default() -> Self {
        Self {
            seed: 0,
            alpha_beta: true,
            quiescence: true,
            piece_square_tables: true,
            null_move: true,
            hash_megabytes: DEFAULT_HASH_MEGABYTES,
            keep_hash: true,
            random_ties: true,
            move_overhead_ms: DEFAULT_MOVE_OVERHEAD_MS,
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
            "option name Quiescence type check default true".to_string(),
            "option name PieceSquareTables type check default true".to_string(),
            "option name NullMove type check default true".to_string(),
            format!(
                "option name Hash type spin default {DEFAULT_HASH_MEGABYTES} min 0 max {MAX_HASH_MEGABYTES}"
            ),
            "option name Clear Hash type button".to_string(),
            "option name KeepHash type check default true".to_string(),
            "option name RandomTies type check default true".to_string(),
            format!(
                "option name Move Overhead type spin default {DEFAULT_MOVE_OVERHEAD_MS} min 0 max {MAX_MOVE_OVERHEAD_MS}"
            ),
        ]
    }

    /// Sets the option `name` to `value`, as sent by
    /// `setoption name <name> [value <value>]`. UCI option names are
    /// case-insensitive.
    ///
    /// `Clear Hash` is a button: it has no value and changes no setting, so
    /// it is only accepted here. Wiping the table is up to its owner
    /// ([`crate::uci::Uci`]), as is making a new table after `Hash` changes.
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
            "quiescence" => {
                self.quiescence = parse_check(value).ok_or_else(invalid)?;
                Ok(())
            }
            "piecesquaretables" => {
                self.piece_square_tables = parse_check(value).ok_or_else(invalid)?;
                Ok(())
            }
            "nullmove" => {
                self.null_move = parse_check(value).ok_or_else(invalid)?;
                Ok(())
            }
            "hash" => {
                let megabytes: usize = value.and_then(|v| v.parse().ok()).ok_or_else(invalid)?;
                if megabytes > MAX_HASH_MEGABYTES {
                    return Err(invalid());
                }
                self.hash_megabytes = megabytes;
                Ok(())
            }
            "clear hash" => Ok(()),
            "move overhead" => {
                let ms: u64 = value.and_then(|v| v.parse().ok()).ok_or_else(invalid)?;
                if ms > MAX_MOVE_OVERHEAD_MS {
                    return Err(invalid());
                }
                self.move_overhead_ms = ms;
                Ok(())
            }
            "keephash" => {
                self.keep_hash = parse_check(value).ok_or_else(invalid)?;
                Ok(())
            }
            "randomties" => {
                self.random_ties = parse_check(value).ok_or_else(invalid)?;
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
            config.set_option("Contempt", Some("16")),
            Err(OptionError::NoSuchOption("Contempt".to_string()))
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

    #[test]
    fn quiescence_is_on_by_default_and_can_be_switched_off() {
        let mut config = EngineConfig::default();
        assert!(config.quiescence);
        assert_eq!(config.set_option("quiescence", Some("false")), Ok(()));
        assert!(!config.quiescence);
        assert!(matches!(
            config.set_option("Quiescence", Some("0")),
            Err(OptionError::InvalidValue { .. })
        ));
        assert_eq!(config.set_option("Quiescence", Some("true")), Ok(()));
        assert!(config.quiescence);
    }

    #[test]
    fn piece_square_tables_are_on_by_default_and_can_be_switched_off() {
        let mut config = EngineConfig::default();
        assert!(config.piece_square_tables);
        assert_eq!(
            config.set_option("PieceSquareTables", Some("false")),
            Ok(())
        );
        assert!(!config.piece_square_tables);
        assert!(matches!(
            config.set_option("piecesquaretables", Some("0")),
            Err(OptionError::InvalidValue { .. })
        ));
        assert_eq!(config.set_option("piecesquaretables", Some("true")), Ok(()));
        assert!(config.piece_square_tables);
    }

    #[test]
    fn null_move_is_on_by_default_and_can_be_switched_off() {
        let mut config = EngineConfig::default();
        assert!(config.null_move);
        assert_eq!(config.set_option("NullMove", Some("false")), Ok(()));
        assert!(!config.null_move);
        assert!(matches!(
            config.set_option("nullmove", Some("off")),
            Err(OptionError::InvalidValue { .. })
        ));
        assert_eq!(config.set_option("nullmove", Some("true")), Ok(()));
        assert!(config.null_move);
    }

    #[test]
    fn hash_is_16_megabytes_by_default_and_can_be_changed() {
        let mut config = EngineConfig::default();
        assert_eq!(config.hash_megabytes, 16);
        assert_eq!(config.set_option("Hash", Some("0")), Ok(()));
        assert_eq!(config.hash_megabytes, 0);
        assert_eq!(config.set_option("hash", Some("1024")), Ok(()));
        assert_eq!(config.hash_megabytes, 1024);
    }

    #[test]
    fn bad_hash_values_are_rejected() {
        let mut config = EngineConfig::default();
        for value in [None, Some("x"), Some("-1"), Some("1025")] {
            assert!(matches!(
                config.set_option("Hash", value),
                Err(OptionError::InvalidValue { .. })
            ));
        }
        assert_eq!(config.hash_megabytes, 16);
    }

    #[test]
    fn clear_hash_is_a_button_without_a_value() {
        let mut config = EngineConfig::default();
        assert_eq!(config.set_option("Clear Hash", None), Ok(()));
        assert_eq!(config, EngineConfig::default());
    }

    #[test]
    fn keep_hash_and_random_ties_are_on_by_default_and_can_be_switched_off() {
        let mut config = EngineConfig::default();
        assert!(config.keep_hash && config.random_ties);
        assert_eq!(config.set_option("KeepHash", Some("false")), Ok(()));
        assert_eq!(config.set_option("RandomTies", Some("false")), Ok(()));
        assert!(!config.keep_hash && !config.random_ties);
        for name in ["KeepHash", "RandomTies"] {
            assert!(matches!(
                config.set_option(name, Some("off")),
                Err(OptionError::InvalidValue { .. })
            ));
        }
    }

    #[test]
    fn move_overhead_is_checked() {
        let mut config = EngineConfig::default();
        assert_eq!(config.move_overhead_ms, 50);
        assert_eq!(config.set_option("Move Overhead", Some("300")), Ok(()));
        assert_eq!(config.move_overhead_ms, 300);
        for value in ["5001", "-1", "x"] {
            assert!(
                config.set_option("move overhead", Some(value)).is_err(),
                "{value}"
            );
        }
        assert_eq!(config.set_option("Move Overhead", Some("0")), Ok(()));
        assert_eq!(config.move_overhead_ms, 0);
    }
}
