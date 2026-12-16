# gpui_platform_macos

crates.io's `gpui_platform_macos` 0.3.0 with two changes for ELYTerminal, which takes it through `[patch.crates-io]`.

gpui's `ClipboardItem` holds text, an image and files together, and the pasteboard wrote one of them at most: two entries went as their text alone, and files never went. kitty's clipboard protocol, OSC 5522, writes and reads them together. The pasteboard now writes every entry, files as file URLs, each its own pasteboard item, text and images on the first; and reads every kind it holds: its files, its text and the first image format gpui knows.

AccessKit hosts on gpui's view through its plain `Adapter`, as zed#65186 does. `SubclassingAdapter` set the content view's class back as a window closed, which dropped the KVO AppKit's Touch Bar finder had set on it, and the next display cycle aborted.

Remove this fork once a gpui release writes and reads a whole `ClipboardItem` on macOS and hosts AccessKit without subclassing the content view.
