# OxyBrush in WebOS

The verified WebOS build uses Rust nightly-2026-11-16 with the `wasm32-unknown-unknown` target, Trunk 0.21.14, and wasm-bindgen 0.2.130. Run from the repository root.

```sh
RUSTUP_TOOLCHAIN=nightly-2026-11-16 sh scripts/build-web.sh /path/to/browser-dist
```

Serve the distribution over HTTPS or loopback HTTP in a browser with WebGPU. For the WebOS app package, place the distribution in `native/` and use `mount.mjs` as `index.mjs` beside WebOS's `binary-studio.mjs` and `workspace.css`. Include `LICENSE-MIT` and `LICENSE-APACHE`.

The WebOS window connects the native sculpt editor to Files for editable `.oxb` projects. Each open tab has its own Files binding, and a save marks the editor clean after Files confirms the saved revision. Use the desktop build for the shared alpha library and native file commands such as mesh export.

In the hosted editor, Help includes the sculpting guide, shortcuts, system information and About. WebOS delivers browser updates.

The browser platform code derives from the OxyBrush patches in [OpenPlayground at 4317d6b7](https://github.com/daijro/openplayground/tree/4317d6b7ec991926713fd1af1bc715c42c0e8a55/patches), licensed MIT or Apache-2.0.
