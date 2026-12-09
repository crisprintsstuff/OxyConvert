# AGENTS.md — instructions for AI coding agents

This file tells AI agents (Claude Code, Codex, Copilot, Cursor, Antigravity, and others) how to work on OxyConvert. Humans should read [CONTRIBUTING.md](CONTRIBUTING.md); everything here is consistent with it, and where the two differ, CONTRIBUTING.md and the documents it links win.

## Project in one paragraph

OxyConvert is a pure-Rust desktop application and CLI tool that converts scripts and plugins from ZBrush (ZScript / compiled `.zsc` / ZIP installers), Blender (`bpy` Python / `.zip`), and Nomad Sculpt (JavaScript / JSON presets) into the **`.oxyaddon`** packaging standard for OxyBrush. It supports dual targeting: in-process WebAssembly plugins (`kind: "wasm"`, RFC 0011) and background Python addons (`kind: "python"`).

## Repository layout

```
OxyConvert/
  src/
    converters/
      mod.rs        ScriptConverter trait, ecosystem detection, universal conversion dispatch
      zbrush.rs     ZScript command parser, compiled .zsc reader, ZBrush installer ZIP unpacker
      blender.rs    bl_info parser, bpy.ops transpiler, Blender zip addon converter
      nomad.rs      Nomad Sculpt JavaScript & JSON preset parser/transpiler
      wasm.rs       WebAssembly in-app plugin generator (.wat) according to OxyBrush RFC 0011
    package/
      bundle.rs     AddonPackage archive packer/unpacker, ZIP entry validator
      manifest.rs   AddonManifest, SourceEcosystem, AddonCategory, UiBinding, safe_stem
      installer.rs  Detects OxyBrush plugins folder across platforms, deploys packages
    ui/
      app.rs        eframe::App implementation, dual-pane studio, menus, toolbar
      file_dialog.rs Built-in modal file browser, bookmarks, filtering
      theme.rs      Graphite, ZBrush Classic, Charcoal, Slate, Warm Umber, High Contrast
      widgets.rs    Custom buttons, badges, chips, section headers
    api/            Local Suite API, MCP, discovery, and client
    cli.rs          CLI subcommands (convert, pack, unpack, install, inspect, list, spec, gui)
    lib.rs          Library exports
    main.rs         Desktop application entrypoint
  packaging/
    icons/          Application icons (.ico)
    windows/        installer.nsi (NSIS installer), oxyconvert.iss (Inno Setup)
  SPEC_OXYADDON.md  Formal specification of the .oxyaddon package standard
  Cargo.toml        Project configuration and dependencies
  rust-toolchain.toml Pinned compiler toolchain
```

## Commands

Use the Rust toolchain pinned in `rust-toolchain.toml` and run the CI checks before each commit.

```bash
cargo fmt --all --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test
```

Useful packaging & cross-compilation commands:

```bash
# Build native Linux binary
cargo build --release

# Cross-compile native Windows release binary (x86_64-pc-windows-msvc)
cargo xwin build --release --target x86_64-pc-windows-msvc

# Build Windows Setup installer (.exe) via NSIS
cd packaging/windows && makensis installer.nsi

# Run CLI conversion
cargo run -- convert <input_script_or_zip> -o <output.oxyaddon>
```

## Architecture invariants (do not break)

1. **Pure Rust and Safety.** No unsafe code (`#[forbid(unsafe_code)]` is enforced). No external C/C++ toolchain dependencies needed for core logic.
2. **Dual-Targeting Support.** An `.oxyaddon` can target either in-app WebAssembly (`kind: "wasm"`) or Python (`kind: "python"`). Both manifests must conform 100% to OxyBrush's `oxy_plugin::addon::inspect` and `Manifest::parse`.
3. **Safe File Operations.** Keep extraction inside the selected destination and installs inside `<plugins>/<id>/`. Reject traversal, absolute paths, and archives that exceed extraction limits.
4. **Unique Package IDs.** Manifest IDs and directory stems must be uniquely formatted using `safe_stem()`. Never use hardcoded or generic IDs like `com_example_addon` that could overwrite user plugins.
5. **Lossless Companion Assets.** ZBrush materials (`.ZMT`), textures (`.psd`), Substance files (`.spp`), and meshes (`.obj`) bundled inside source archives must be preserved in the `.oxyaddon`'s `assets/` directory.

## Clean-room & Legal Guidelines

- Follow the [clean-room and licensing rules](CONTRIBUTING.md#clean-room-and-licensing). Use public API and format documentation, cite the sources used for compatibility changes, and check in original synthetic fixtures.

## Workflow

- Work on a feature branch and open a pull request. Never push directly to `main`. Leave approvals and merges to the maintainer unless they explicitly authorize the action.
- Sign off each commit with `git commit -s` and explain why the change is needed. Run the checks above and report the platforms, conversion paths, and desktop interactions actually verified.
- Add targeted tests for changes to parsers, converters, package handling, and user interactions. Update the README and `.oxyaddon` spec in the same change when their documented behavior changes.
- Keep conversion local and free of telemetry. Restrict suite IPC to authenticated loopback connections and make new background services opt-in. Follow the [local operation rules](CONTRIBUTING.md#local-operation) when changing the existing API.
- Preserve source files and existing installs. Stage writes and validate the finished package before replacing an installed add-on. Keep filesystem and archive processing off the UI thread when it can block interaction.

## Releases

- Follow the [release procedure](CONTRIBUTING.md#releases). Prepare versions, notes, and packaging verification on a branch, then hand the release PR and intended `v<version>` tag to the maintainer.
- The maintainer merges the release PR, selects the merged commit on `main` for the matching tag, and publishes the GitHub release. Get explicit authorization for those actions and for any changes to existing tags, releases, or published assets.
- Treat the current [Release Builds workflow](.github/workflows/release.yml) as publication-capable even on manual runs. The release procedure lists the safeguards it needs before it can be used to rehearse packages safely.

When scaffolding another Oxy repository, add its own `AGENTS.md` with these branch, sign-off, verification, and maintainer release rules. Adapt the test commands and package list to the app.
