# Contributing to OxyConvert

Thank you for your interest in contributing to OxyConvert!

## Development Setup

Use the Rust toolchain pinned in [`rust-toolchain.toml`](rust-toolchain.toml). Run the same checks as [CI](.github/workflows/ci.yml) before committing.

```bash
cargo fmt --all --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test
```

## Pull Requests

- Work on a feature branch and open a PR against `main`. The maintainer handles approvals and merges unless they explicitly authorize the action.
- Sign off every commit with `git commit -s` under the [Developer Certificate of Origin](https://developercertificate.org/). Explain the reason for the change.
- Add regression tests for behavior changes and unit tests for new parser or transpiler rules. Validate changed packages against the [OxyBrush add-on spec](SPEC_OXYADDON.md), including the affected Python or WebAssembly path. Exercise changed desktop interactions in the app and include a screenshot for visual changes.
- Keep the README, spec, and any affected user documentation current in the same PR. Record the platforms and scenarios verified, and note any compatibility limits the user needs to know. Write a design proposal before changing the `.oxyaddon` format or Suite API contract incompatibly.

## Code Guidelines

- **Safety**: `unsafe_code = "forbid"` is enabled project-wide. All code must be 100% safe Rust.
- **Styling & Design Language**. Build on the OxyBrush suite’s palettes and Inter typography. Use rounded, inset editor panes and compact controls suited to conversion work.
- Follow [AGENTS.md](AGENTS.md#architecture-invariants-do-not-break) for package IDs, validated archive paths, and companion assets. Keep source files intact and stage installs so an incomplete conversion or failed write cannot replace a working add-on.

## Clean Room and Licensing

- Use public grammar, format, and API documentation and original examples for interoperability. Cite those sources and record what was verified. Never use leaked or decompiled code or bypass proprietary protections.
- Keep dependencies and ported code compatible with the project's MIT or Apache-2.0 licensing. Never copy GPL or AGPL code, including Blender's. Use public documentation when implementing compatibility with these projects.
- Ship original or compatible openly licensed assets and preserve required attribution. Refer to other products by name for input compatibility and interoperability. Use original names, icons, and interface artwork for OxyConvert features.
- Use original synthetic fixtures in the repository. Keep proprietary scripts, compiled `.zsc` files, `.ZMT` materials, third-party add-on archives, and user conversion samples outside Git. Package companion files supplied by the user only when they have the rights to use them.

## Local Operation

- Keep local conversions and installation free of telemetry and outbound network access. Keep the Suite API and MCP on `127.0.0.1`, require a session token, and keep discovery credentials on the local machine.
- Background services require explicit opt-in. Start the local Suite API through the Suite menu or the explicit `oxyconvert api` command. Keep both entry points usable by local integrations.

## Releases

1. Prepare a release PR from `main`. Use [semantic versioning](https://semver.org/), update `Cargo.toml` and `Cargo.lock` together, record user-facing changes in `CHANGELOG.md`, and write the release notes in `docs/releases/v<version>.md`. Update the README when the release changes the download or usage instructions.
2. Verify CI and rehearse the packages with the [Release Builds workflow](.github/workflows/release.yml). Run it manually on the branch or use its PR checks when packaging changes. It uploads the Windows NSIS installer, Windows portable ZIP, Linux x86-64 tarball, universal macOS DMG, and `SHA256SUMS.txt` as test artifacts. Smoke-test installation or launch and hand the maintainer the PR, results, and intended tag.
3. The maintainer merges the PR and publishes the GitHub release using a matching `v<version>` tag targeting the merged commit on `main`. Mark prerelease versions as prereleases. The workflow checks the tag and notes against that commit before building. It fills a blank description from the checked-in release notes. Leave existing tags, releases, and published assets to the maintainer.
4. Confirm the published release has the expected notes, packages, and `SHA256SUMS.txt`. Check that the asset names and checksums match the tagged version. For prereleases, prepare a tester announcement for the maintainer with the download link, main changes, and what to test.

## Licensing

Contributions are licensed under either:
- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option.
