Two crates as crates.io has them, each with one change marked `kurashi:` in its source. Both are worth offering upstream.

| Crate | Change | Why |
| --- | --- | --- |
| `softbuffer` 0.4.8 (MIT or Apache-2.0; without its examples, benches and tests) | `src/backends/wayland/buffer.rs`: buffers are `Argb8888`, not `Xrgb8888` | iced's software renderer writes premultiplied pixels with alpha, and the compositor was told to ignore the alpha: every bar and card stood in an opaque black block. The GPU renderer does not use this crate |
| `iced_wgpu` 0.14.0 (MIT) | `src/image/atlas.rs`: the atlas for pictures starts at 512×512, not 2048×2048 | every window has one of its own from its first frame on: 16 MiB of GPU memory for each bar, corner strip and card. A larger picture is laid over several tiles, which the crate does anyway |
