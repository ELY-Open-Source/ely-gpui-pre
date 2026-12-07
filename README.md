# ely-gpui-pre

crates.io's `gpui-pre`, `gpui-pre-windows`, `gpui-pre-macos` and `gpui-pre-linux` with the changes ELYTerminal, ElyOffice and Ely's components need, in one repository, one folder per crate.

## Branches

One branch per upstream version, named after it: `0.3.15` holds 0.3.15. On each branch the first commit is that version's four crates as crates.io publishes them, unchanged; each later commit is one change and names the project and commit it came from. `main` holds only this file.

## Use

Take all four crates from one commit of one branch:

```toml
[patch.crates-io]
gpui-pre = { git = "https://github.com/ELY-Open-Source/ely-gpui-pre.git", rev = "<commit>" }
gpui-pre-windows = { git = "https://github.com/ELY-Open-Source/ely-gpui-pre.git", rev = "<commit>" }
gpui-pre-macos = { git = "https://github.com/ELY-Open-Source/ely-gpui-pre.git", rev = "<commit>" }
gpui-pre-linux = { git = "https://github.com/ELY-Open-Source/ely-gpui-pre.git", rev = "<commit>" }
```

Cargo finds each package by name in its folder; the repository has no workspace manifest.

## License

As upstream's: Apache-2.0. Each crate folder carries upstream's `LICENSE-APACHE`.
