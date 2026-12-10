# Changelog

## Unreleased

- Report translated operations, skipped operations, and review items with source-line links where available.
- Convert supported script operations to Python and preserve authored WebAssembly modules when editing existing packages.
- Check packages with OxyBrush’s loader before direct installation. Editing the output or manifest invalidates the check.

## [0.2.1]

- Start with an empty editor and make the bundled example available from the main workspace.
- Open scripts and packages from the desktop file history, OxyStudio, or the `oxyconvert open` command.
- Open `.oxyaddon` files in the desktop app through the Windows file association and use the current OxyBrush plug-ins directory for direct installation.

## [0.2.0]

- Refreshed the desktop with the suite’s Sculptor colors, Inter typography, rounded editor panes, resizable layout, and a single row of output tabs.
- Preserve imported WebAssembly text, native plug-in command metadata, icons, and companion assets when saving a package. Switching sources clears package-specific state from the previous file.
- Start and stop the loopback API from the Suite menu. Desktop and CLI sessions require a bearer token and discoverable sessions store it in the local discovery file.
- Rehearse Windows, Linux, and macOS packages as GitHub Actions artifacts. Published releases include SHA-256 checksums and use the checked-in notes when the release description is blank.

[0.2.1]: https://github.com/crisprintsstuff/OxyConvert/releases/tag/v0.2.1
[0.2.0]: https://github.com/crisprintsstuff/OxyConvert/releases/tag/v0.2.0
