//! OxyConvert: Universal ZBrush, Blender, and Nomad Sculpt to .oxyaddon converter.

pub mod api;
pub mod cli;
pub mod converters;
pub mod package;
mod private_file;
mod recent;
pub mod ui;

pub use api::{OxcClient, ServerHandle, start_server};
pub use cli::{Cli, Commands};
pub use converters::{ConversionOptions, ConversionResult, convert_script, detect_ecosystem};
pub use package::{AddonCategory, AddonManifest, AddonPackage, SourceEcosystem};
pub use ui::OxyConvertApp;
