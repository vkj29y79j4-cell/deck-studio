GPUI 0.2.2 from crates.io, Apache-2.0. See LICENSE-APACHE.
Only library sources and build resources are included. Cargo.toml omits the upstream example and integration test targets.

Deck Studio changes the transient Metal multisample attachment in src/platform/mac/metal_renderer.rs. Apple GPUs on native arm64 use memoryless storage. The 4x sample count, resolve texture, blending and shaders are unchanged. The attachment is render-target-only. Its pass must continue to clear on load and resolve on store. Do not read the multisample attachment in a later pass.
