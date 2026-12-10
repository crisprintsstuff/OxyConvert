<p align="center">
  <img src="packaging/icons/oxybrush-128.png" alt="OxyConvert icon" width="96">
</p>

<h1 align="center">OxyConvert</h1>

<p align="center"><strong>Universal bridge & converter: ZBrush, Blender, and Nomad Sculpt plugins into OxyBrush .oxyaddon packages.</strong></p>

<p align="center">
  <a href="https://github.com/crisprintsstuff/OxyConvert/releases"><img alt="release" src="https://img.shields.io/github/v/release/crisprintsstuff/OxyConvert?include_prereleases&logo=github&label=release"></a>
  <a href="https://github.com/crisprintsstuff/OxyConvert/actions/workflows/ci.yml"><img alt="CI" src="https://img.shields.io/github/actions/workflow/status/crisprintsstuff/OxyConvert/ci.yml?branch=main&label=CI&logo=githubactions&logoColor=white"></a>
  <img alt="stage" src="https://img.shields.io/badge/stage-beta-blue">
  <a href="rust-toolchain.toml"><img alt="language" src="https://img.shields.io/badge/language-Rust%201.99-dea584?logo=rust"></a>
  <img alt="platform" src="https://img.shields.io/badge/platform-Windows%20%7C%20Linux%20%7C%20macOS-0078d4">
  <a href="#license"><img alt="license" src="https://img.shields.io/badge/license-MIT%2FApache--2.0-4c1"></a>
</p>

<p align="center">
  <a href="https://github.com/crisprintsstuff/OxyConvert/releases/latest"><b>Download</b></a> ·
  <a href="#quick-start-gui"><b>Studio GUI</b></a> ·
  <a href="#cli-usage"><b>CLI Reference</b></a> ·
  <a href="SPEC_OXYADDON.md"><b>.oxyaddon Spec</b></a> ·
  <a href="CONTRIBUTING.md"><b>Contributing</b></a> ·
  <a href="https://github.com/crisprintsstuff/OxyConvert/issues"><b>Report Issue</b></a>
</p>

---

## Overview

**OxyConvert** is an open-source desktop studio and high-throughput command-line tool built in pure safe Rust. It bridges existing digital sculpting pipelines by transpiling scripts, macros, and plugins from **Pixologic / Maxon ZBrush**, **Blender 3D**, and **Nomad Sculpt** into the standardized **`.oxyaddon`** package ecosystem designed for [**OxyBrush**](https://github.com/crisprintsstuff/OxyBrush).

OxyConvert translates supported operations into Python add-ons that use the OxyBrush SDK. It can also open, validate, and repack authored WebAssembly add-ons, preserving their existing module and native manifest.

---

## Downloads & Installation

Pre-built binaries are available for Windows, Linux, and macOS on the **[Releases](https://github.com/crisprintsstuff/OxyConvert/releases/latest)** page. See the [0.2.1 release notes](docs/releases/v0.2.1.md).

| Platform | Format | Description |
|---|---|---|
| **Windows 10 / 11** (x86_64) | [`.exe Installer`](https://github.com/crisprintsstuff/OxyConvert/releases/latest) | NSIS setup with desktop shortcuts, Start Menu integration, and `.oxyaddon` file association. |
| **Windows 10 / 11** (x86_64) | [`.zip Portable`](https://github.com/crisprintsstuff/OxyConvert/releases/latest) | Standalone portable executable bundle (no admin required). |
| **Linux** (x86_64 glibc 2.31+) | [`.tar.gz`](https://github.com/crisprintsstuff/OxyConvert/releases/latest) | Portable archive containing the `oxyconvert` binary and desktop metadata. |
| **macOS 11+** (Universal) | [`.dmg Disk Image`](https://github.com/crisprintsstuff/OxyConvert/releases/latest) | Drag-and-drop universal application bundle supporting both Apple Silicon (M1/M2/M3/M4) and Intel x86_64. |

---

## Supported Input Ecosystems

| Ecosystem | Inputs Detected | Transpilation Output |
|---|---|---|
| **ZBrush** | `.txt` (ZScript source), `.zsc` (compiled binary tokens), `.zip` multi-file installers | Translates supported ZScript commands to Python. Compiled scripts produce a starting point for a manual port. Preserves companion assets from ZBrush ZIPs. |
| **Blender** | `.py` (single-file scripts / add-ons), `.zip` add-on archives | Reads add-on metadata and translates supported operations in the selected Python file. |
| **Nomad Sculpt** | `.js` (Nomad JavaScript plugins), `.json` (tool & brush presets) | Maps supported brush settings and operations to OxyBrush Python calls. |

---

## Features

- **Dual-Pane Studio GUI:**
  - Modern dark themes (Graphite, Charcoal, Slate, Warm Umber, ZBrush Classic).
  - Edit a source alongside its Python output, manifest, and conversion report. Authored WebAssembly text is editable when included in an imported package.
- **Conversion preflight:** See translated operations and skipped commands, jump to their source lines when available, and check the finished archive with OxyBrush’s plug-in loader before installing.
- **Unique Package Namespacing:**
  - Dynamically sanitizes plugin names and IDs into isolated filesystem stems (`safe_stem()`). Never overwrites existing user plugins with generic folder names.
- **Lossless Companion Asset Packaging:**
  - Automatically identifies, validates, and routes textures (`.png`, `.jpg`, `.psd`), materials (`.ZMT`), and meshes (`.obj`) into the `.oxyaddon` `assets/` subfolder.
- **Direct installation after validation.**
  - Automatically detects OxyBrush plugin repositories across Windows (`AppData/Local/OxyBrush/plugins`), Linux (`~/.local/share/oxybrush/plugins`), and macOS (`~/Library/Application Support/OxyBrush/plugins`).
- **100% Safe Pure Rust:**
  - Enforces `#[forbid(unsafe_code)]` across the entire codebase.
  - Zero external C/C++ build toolchains required for core conversion routines.

---

## Quick Start (GUI)

Launch the interactive studio:

```bash
# Launch GUI directly
oxyconvert gui

# Or run without arguments to start the desktop interface
oxyconvert
```

1. Click **Open…** or drop a supported script, archive, or `.oxyaddon` into the window.
2. Review the runtime and **Report**. Converted scripts use Python. An imported add-on keeps its chosen runtime. Click a line number to jump to the original source when available.
3. Review the **Manifest** or generated **Python**, and choose **Check Package…** when you’re ready to install. A successful check enables **Install to OxyBrush**. Editing the output or manifest requires a fresh check.
4. Choose **Save Package…** to export a `.oxyaddon` for further editing, testing, or installation.

The package check uses the OxyBrush Beta plug-in loader (API 1–7) without invoking a plug-in command. It checks the Python entry file or loads the WebAssembly module. Test the add-on’s behavior in your target OxyBrush version.

On a fresh launch, choose **Try an example** to explore a conversion. **File → Open Recent** lists the files you opened and the packages you saved. OxyStudio can also show this local history in **Recent**. Use `oxyconvert open "path/to/file.oxyaddon"` to open a file in the desktop app from the command line.

To install into a specific OxyBrush build, save the package and open **Plugins → Install add-on…** in that app. This works for OxyBrush Beta and gives you control when installations use different plug-in folders.
Direct installation uses the native OxyBrush data folder, or the Linux Flatpak data folder if it is the only one found. Set `OXYBRUSH_PLUGINS_DIR` to choose a specific folder for direct installation.

The desktop uses the OxyBrush suite’s Sculptor colors and Inter typography, with rounded source and output panes and a compact conversion toolbar. Switch to Graphite or choose a different accent in **Appearance**. [Inter font license](assets/fonts/OFL.txt)

---

## CLI Reference

`oxyconvert` includes a complete CLI suite suitable for build scripts, CI pipelines, and batch conversions:

### 1. Convert Scripts or ZIP Packages

The `convert` command generates a Python add-on and prints conversion findings.

```bash
# Convert a ZBrush ZScript
oxyconvert convert path/to/plugin.txt -o plugins/my_plugin.oxyaddon

# Convert a Blender add-on ZIP
oxyconvert convert path/to/blender_addon.zip -o plugins/blender_addon.oxyaddon

# Specify custom metadata
oxyconvert convert script.txt --name "Sculpt Master" --author "Artist"
```

### 2. Inspect an Existing .oxyaddon Package
```bash
oxyconvert inspect path/to/plugin.oxyaddon
```

### 3. Direct Installation into OxyBrush
```bash
# Install a package directly into the user's OxyBrush plugins folder
oxyconvert install path/to/plugin.oxyaddon
```

### 4. Pack & Unpack Archives
```bash
# Unpack a .oxyaddon package to inspect or modify contents
oxyconvert unpack path/to/plugin.oxyaddon -o unpacked_dir/

# Pack a directory back into an .oxyaddon package
oxyconvert pack unpacked_dir/ -o repacked_plugin.oxyaddon
```

### 5. List Installed Plugins
```bash
oxyconvert list
```

### 6. Start the Suite API & MCP Server
```bash
# Launch the headless Suite API and MCP server
oxyconvert api --port 8990

# Or with custom authentication token
oxyconvert api --port 8990 --token my_secure_token
```

### 7. Print the Official Specification
```bash
oxyconvert spec
```

---

## Suite API & Inter-Process Communication (IPC)

OxyConvert provides a pure safe-Rust loopback API server (`127.0.0.1`) that allows sibling creative suite applications—including [**OxyLauncher**](https://github.com/crisprintsstuff/OxyLauncher), [**OxyBrush**](https://github.com/crisprintsstuff/OxyBrush), **OxyTools**, **OxyPixel**, and **OxyChar**—to communicate, detect ecosystems, convert scripts, inspect packages, and deploy plugins on the fly.

### Start a local session

In the desktop app, choose **Suite → Start Local API**. Use **Stop Local API** to end the session. From a terminal, `oxyconvert api` starts the same service. The service binds to `127.0.0.1` and requires a bearer token. OxyConvert generates a new token when you start a session unless you provide one with `--token`.

Local integrations can read the endpoint and token from the discovery file. When using `--no-discovery`, provide `--token` and pass it directly to your client. Existing HTTP, JSON-RPC, and MCP clients can send the token in the `Authorization: Bearer …` header. The Rust client reads it automatically when you use `OxcClient::discover()`.

### Discovery file

- Linux uses `~/.local/share/OxyLabs/oxyconvert-api.json` or the equivalent under `$XDG_DATA_HOME`.
- macOS uses `~/Library/Application Support/OxyLabs/oxyconvert-api.json`.
- Windows uses `%LOCALAPPDATA%\OxyLabs\oxyconvert-api.json`.

```json
{
  "app": "OxyConvert",
  "version": "0.2.0",
  "endpoint": "http://127.0.0.1:8990",
  "port": 8990,
  "token": "<session-token>",
  "pid": 12345,
  "started_at_secs": 1731110000
}
```

### Endpoints Reference

| Method | Endpoint | Description |
|---|---|---|
| `GET` | `/api/v1/status` | OxyConvert capabilities, runtimes, and installed plugin counts |
| `POST` | `/api/v1/detect` | Detect source ecosystem (`zbrush`, `blender`, `nomad`) from code or filename |
| `POST` | `/api/v1/convert` | Transpile scripts/archives to `.oxyaddon` (returns manifest, WAT/Python, and optional Base64 bundle) |
| `POST` | `/api/v1/inspect` | Inspect `.oxyaddon` packages from file path or Base64 payload |
| `POST` | `/api/v1/install` | Deploy an `.oxyaddon` package directly into OxyBrush |
| `GET` | `/api/v1/list` | List all installed plugins in the OxyBrush plugins directory |
| `POST` | `/api/v1/uninstall` | Remove an installed plugin from OxyBrush by ID |
| `POST` | `/rpc` | JSON-RPC 2.0 interface (`oxc.*` methods) |
| `POST` | `/mcp` | Model Context Protocol (MCP) server for local AI coding agents (`initialize`, `tools/list`, `tools/call`) |

### Using the Rust Client Library
Sibling suite applications written in Rust can interact with OxyConvert directly using `oxyconvert::api::OxcClient`:

```rust
use oxyconvert::api::{OxcClient, ConvertRequest};

// Automatically discover running OxyConvert instance
let client = OxcClient::discover().expect("OxyConvert is running");

// Query status
let status = client.status().unwrap();
println!("OxyConvert status: {}", status.status);

// Convert a ZScript to an OxyBrush Python add-on
let result = client.convert(ConvertRequest {
    source: Some("[IButton, \"Deform\", \"Scale\", [VarSet, s, 1.2]]".into()),
    runtime: Some("python".into()),
    install_direct: Some(true),
    ..Default::default()
}).unwrap();

println!("Transpiled into plugin: {:?}", result.manifest.unwrap().id);
```

---

## Building from Source

### Prerequisites
- Use the [Rust toolchain](https://www.rust-lang.org/) pinned in `rust-toolchain.toml`.

```bash
# Clone the repository
git clone https://github.com/crisprintsstuff/OxyConvert.git
cd OxyConvert

# Build native release binary
cargo build --release

# Run test suite
cargo test

# Run code linters
cargo fmt --all --check
cargo clippy --all-targets --all-features -- -D warnings
```

### Cross-Compiling for Windows from Linux
```bash
# Install cargo-xwin and the MSVC target
cargo install cargo-xwin
rustup target add x86_64-pc-windows-msvc

# Build Windows release binary
cargo xwin build --release --target x86_64-pc-windows-msvc

# Build Windows installer using NSIS
makensis packaging/windows/installer.nsi
```

### Cross-Compiling Universal macOS App Bundle
```bash
rustup target add aarch64-apple-darwin x86_64-apple-darwin

# Build both targets
cargo build --release --target aarch64-apple-darwin
cargo build --release --target x86_64-apple-darwin

# Package universal .dmg
packaging/macos/make_app.sh 0.2.1
```

---

## Specification & Standards

OxyConvert follows the formal `.oxyaddon` specification outlined in [**SPEC_OXYADDON.md**](SPEC_OXYADDON.md) and OxyBrush's RFC 0011 (WebAssembly plugin standard).

Packages are standard ZIP archives containing:
```
addon.oxyaddon (ZIP archive)
├── plugin.json        # OxyBrush loader manifest
├── manifest.json      # Extended OxyConvert metadata when packaged by Convert
├── plugin.wat         # Or plugin.wasm, for an authored WebAssembly package
├── main.py            # Default entry point for a Python package
├── assets/            # Companion textures, icons, materials (.ZMT), meshes
└── docs/              # Readme, license, changelog
```

---

## Clean-room & Legal Notice

OxyConvert performs clean-room transpilation through public grammar parsing and documented syntax patterns. It does not circumvent digital rights management or proprietary protections. References to *ZBrush*, *Blender*, and *Nomad Sculpt* are made strictly to denote input format compatibility.

---

## License

Dual-licensed under either:
- **MIT License** ([LICENSE-MIT](LICENSE-MIT))
- **Apache License, Version 2.0** ([LICENSE-APACHE](LICENSE-APACHE))

at your option.
