# .oxyaddon Package Specification (Version 1.0)

The `.oxyaddon` system is the standard package distribution and installation format for plugins, tools, procedural generators, and pipeline extensions across **OxyBrush** and the **Oxy** creative suite.

---

## 1. Package Structure

An `.oxyaddon` file is a ZIP-compressed archive (or directory) containing the following structure:

```text
my_tool.oxyaddon/
├── plugin.json           # REQUIRED by OxyBrush: runtime kind and loader metadata
├── manifest.json         # Extended metadata written by OxyConvert
├── main.py               # Default entry script for kind: "python"
├── plugin.wat            # Or plugin.wasm, for kind: "wasm"
├── icon.png              # OPTIONAL: 64x64 or 128x128 PNG icon for OxyBrush menus
├── README.md             # OPTIONAL: Documentation and usage instructions
├── LICENSE               # OPTIONAL: License file
└── lib/                  # OPTIONAL: Additional python helper modules or assets
    └── utils.py
```

---

## 2. Manifest Schema (`manifest.json`)

The manifest contains all metadata needed by OxyBrush and OxyConvert:

```json
{
  "$schema": "https://raw.githubusercontent.com/crisprintsstuff/OxyBrush/main/schemas/oxyaddon-v1.json",
  "id": "com.author.addon_id",
  "name": "Human Readable Name",
  "version": "1.0.0",
  "author": "Author Name",
  "description": "Short summary of what this addon does.",
  "category": "Sculpting",
  "target_app": "OxyBrush",
  "entry_point": "main.py",
  "source_ecosystem": "native",
  "min_oxybrush_version": "0.5.0",
  "tags": ["sculpt", "dynamesh", "decimate"],
  "homepage": "https://github.com/author/my-tool",
  "license": "MIT",
  "permissions": [
    "scene:read",
    "scene:modify",
    "mesh:sculpt",
    "io:export"
  ],
  "ui": {
    "menu": "Plugins",
    "submenu": "Sculpting Tools",
    "button_label": "Run My Tool",
    "tooltip": "Execute procedural sculpt operations",
    "shortcut": "Ctrl+Shift+T"
  }
}
```

### Supported Categories:
- `Sculpting`: Brushes, strokes, deformation, curves
- `Topology`: Voxel remesh, decimation, subdivision, polygroups
- `Pipeline`: Import, export, batch processing, LOD generation
- `Procedural`: Primitive generation, spirals, algorithmic forms
- `Materials`: Matcaps, vertex coloring, PBR textures
- `Utility`: Diagnostics, statistics, scene cleanup

### Source Ecosystems:
- `zbrush`: Converted from ZBrush ZScript / ZPlugin
- `blender`: Converted from Blender Python `bpy` addon
- `nomad`: Converted from Nomad Sculpt JavaScript / JSON preset
- `native`: Developed natively with the `oxybrush` Python SDK

---

## 3. Script Execution Model

The runtime is declared in top-level `plugin.json`. Python packages use `"kind": "python"` and an `entry` path, defaulting to `main.py`. For WebAssembly, `"kind": "wasm"` (also the OxyBrush loader default) uses `plugin.wat` or `plugin.wasm` with the API, capabilities, and exported functions expected by the [OxyBrush plug-in loader](https://github.com/crisprintsstuff/OxyBrush-Beta/blob/b0bc9f4d24d49feb6ad3a76a246960708e657fb0/crates/oxy-plugin/src/addon.rs). A native WebAssembly package may omit the Python entry. OxyConvert preserves the authored WebAssembly module and supports extending package metadata with `manifest.json`.

OxyConvert uses OxyBrush’s loader to check an archive before direct installation. For Python, this verifies that the declared entry is present. For WebAssembly, it checks the manifest and loads the module to verify the host interface. The package check leaves verification of command behavior to the target app.

When OxyBrush runs a Python `.oxyaddon`:
1. OxyBrush verifies Python 3 on the host machine.
2. OxyBrush extracts or injects the pure-Python `oxybrush` SDK into `PYTHONPATH`.
3. OxyBrush spawns the worker process in an isolated background thread, passing:
   - `OXYBRUSH_MCP_ENDPOINT`: HTTP JSON-RPC endpoint (e.g. `http://127.0.0.1:41799/mcp`)
   - `OXYBRUSH_MCP_TOKEN`: Temporary authentication bearer token
4. The addon calls `app = oxybrush.attach()` to communicate with the active session.
5. All standard output printed by the script is routed to the OxyBrush status bar and log.

---

## 4. Installation Targets

OxyBrush automatically scans for plugins and `.oxyaddon` packages in:
- **Windows**: `%APPDATA%\oxybrush\plugins\` or `%LOCALAPPDATA%\OxyBrush\plugins\`
- **Linux**: `~/.local/share/oxybrush/plugins/`
- **macOS**: `~/Library/Application Support/oxybrush/plugins/`
- **Portable**: `./plugins/` relative to the `oxybrush` executable
