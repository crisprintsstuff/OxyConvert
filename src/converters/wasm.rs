//! Runtime names used by the OxyBrush package and Suite API.

use serde::{Deserialize, Serialize};

/// Target plugin runtime kind supported by OxyBrush.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum PluginRuntime {
    /// In-app sandboxed WebAssembly plugin (plugin.wat / plugin.wasm).
    /// Runs directly inside OxyBrush's wasmi engine on worker threads with UI sliders & command buttons.
    Wasm,
    /// Python script addon (main.py). Runs as external process via local MCP agent bridge.
    #[default]
    Python,
}

impl PluginRuntime {
    pub const ALL: [PluginRuntime; 2] = [PluginRuntime::Wasm, PluginRuntime::Python];

    pub fn display_name(&self) -> &'static str {
        match self {
            Self::Wasm => "WebAssembly (In-App Plugin)",
            Self::Python => "Python (Agent Addon)",
        }
    }

    pub fn badge(&self) -> &'static str {
        match self {
            Self::Wasm => "⚡ WebAssembly",
            Self::Python => "🐍 Python",
        }
    }
}
