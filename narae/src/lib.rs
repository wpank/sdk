//! Local devnet runner for Nunchi chains.
//!
//! `narae` manages multiple node processes and streams their combined output to an
//! interactive terminal UI. It is usable both as a CLI tool and as a library for
//! test harnesses that need to spin up a local network programmatically.
//!
//! ## Modules
//!
//! - [`config`] — parse a devnet manifest into a [`config::Config`].
//! - [`process`] — spawn and supervise child node processes.
//! - [`tui`] — run the terminal dashboard.
//!
//! ## Examples
//!
//! ```rust,no_run
//! use narae::{config::Config, tui};
//!
//! // Load a devnet config from a manifest file.
//! let config = Config::read_manifest("devnet.toml").unwrap();
//!
//! // Launch all nodes and open the TUI dashboard.
//! tui::run(config, std::env::current_dir().unwrap()).unwrap();
//! ```

commonware_macros::stability_scope!(ALPHA {
pub mod config;
pub mod process;
pub mod tui;

pub use config::{Config, NodeSpec};
pub use process::{Node, NodeStatus};
pub use tui::run;
});
