# ely-gpui-pre

crates.io's `gpui-pre`, `gpui-pre-windows`, `gpui-pre-macos` and `gpui-pre-linux` with the changes ELYTerminal, ElyOffice and Ely's components need, in one repository, one folder per crate. From `0.3.16` there is a fifth, `gpui-pre-d3d11`, where upstream 0.3.16 moved the Windows renderer.

## Branches

One branch per upstream version, named after it: `0.3.15` holds 0.3.15. On each branch the first commit is that version's crates as crates.io publishes them, unchanged (on `0.3.16`, the unchanged copy of `gpui-pre-d3d11` is the second commit); each later commit is one change and names the project and commit it came from. 0.3.16 needs Rust 1.100. `main` holds this file and `.github/workflows/tests.yml`, which runs the version branches' crate tests on Windows, macOS and Linux, nightly and on request.

## Use

Take the crates from one commit of one branch:

```toml
[patch.crates-io]
gpui-pre = { git = "https://github.com/ELY-Open-Source/ely-gpui-pre.git", rev = "<commit>" }
gpui-pre-windows = { git = "https://github.com/ELY-Open-Source/ely-gpui-pre.git", rev = "<commit>" }
gpui-pre-macos = { git = "https://github.com/ELY-Open-Source/ely-gpui-pre.git", rev = "<commit>" }
gpui-pre-linux = { git = "https://github.com/ELY-Open-Source/ely-gpui-pre.git", rev = "<commit>" }
gpui-pre-d3d11 = { git = "https://github.com/ELY-Open-Source/ely-gpui-pre.git", rev = "<commit>" }
```

`0.3.15` takes the first four. Cargo finds each package by name in its folder; the repository has no workspace manifest.

## License

As upstream's: Apache-2.0. Each crate folder carries upstream's `LICENSE-APACHE`.
