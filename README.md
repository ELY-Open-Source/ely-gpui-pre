# ely-gpui-pre

Patched crates.io GPUI crates with the changes ELYTerminal, ElyOffice and Ely's components need, in one repository, one folder per crate.

- `gpui-0.3.0` patches Zed's official `gpui`, `gpui_platform_windows`, `gpui_platform_macos`, `gpui_platform_linux` and `gpui_renderer_d3d11` 0.3.0.
- `0.3.16` patches `gpui-pre`, `gpui-pre-windows`, `gpui-pre-macos`, `gpui-pre-linux` and `gpui-pre-d3d11` 0.3.16.
- `0.3.15` patches the first four `gpui-pre*` crates at 0.3.15.

## Branches

One branch per upstream version: `0.3.15` and `0.3.16` hold `gpui-pre` snapshots; `gpui-0.3.0` holds Zed's official `gpui` 0.3.0 with all 83 fixes from `0.3.16` replayed, and back on 0.3.16's AccessKit 0.25, `zed-xim` 0.4.0-zed and oo7 0.6. On each branch the first commit is that version's crates as crates.io publishes them, unchanged (on `0.3.16`, the unchanged copy of `gpui-pre-d3d11` is the second commit); each later commit is one change and names the project and commit it came from. `0.3.16` and `gpui-0.3.0` need Rust 1.100. `main` holds this file and `.github/workflows/tests.yml`, which runs the version branches' crate tests on Windows, macOS and Linux, nightly and on request.

## Use

Take the crates from one commit of one branch. For `gpui-0.3.0` (Zed's `gpui` 0.3.0):

```toml
[patch.crates-io]
gpui = { git = "https://github.com/ELY-Open-Source/ely-gpui-pre.git", rev = "<commit>" }
gpui_platform_windows = { git = "https://github.com/ELY-Open-Source/ely-gpui-pre.git", rev = "<commit>" }
gpui_platform_macos = { git = "https://github.com/ELY-Open-Source/ely-gpui-pre.git", rev = "<commit>" }
gpui_platform_linux = { git = "https://github.com/ELY-Open-Source/ely-gpui-pre.git", rev = "<commit>" }
gpui_renderer_d3d11 = { git = "https://github.com/ELY-Open-Source/ely-gpui-pre.git", rev = "<commit>" }
```

For the older `0.3.16` and `0.3.15` (`gpui-pre`) branches (`0.3.15` takes the first four):

```toml
[patch.crates-io]
gpui-pre = { git = "https://github.com/ELY-Open-Source/ely-gpui-pre.git", rev = "<commit>" }
gpui-pre-windows = { git = "https://github.com/ELY-Open-Source/ely-gpui-pre.git", rev = "<commit>" }
gpui-pre-macos = { git = "https://github.com/ELY-Open-Source/ely-gpui-pre.git", rev = "<commit>" }
gpui-pre-linux = { git = "https://github.com/ELY-Open-Source/ely-gpui-pre.git", rev = "<commit>" }
gpui-pre-d3d11 = { git = "https://github.com/ELY-Open-Source/ely-gpui-pre.git", rev = "<commit>" }
```

Cargo finds each package by name in its folder; the repository has no workspace manifest.

## License

As upstream's: Apache-2.0. Each crate folder carries upstream's `LICENSE-APACHE`.
