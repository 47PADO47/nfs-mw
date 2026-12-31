# Patched crates

Copies of crates.io crates that need a fix no release has yet. `[patch.crates-io]` in the workspace `Cargo.toml` puts
them in place of the published ones. They are not workspace members, so our formatting, lints and file-size limit do
not apply. Change nothing in them beyond what is listed here.

## wgpu-hal 30.0.1

From https://crates.io/crates/wgpu-hal/30.0.1 (MIT OR Apache-2.0), without its examples and dev-dependencies.

- `src/vulkan/swapchain/native.rs`: gfx-rs/wgpu#11000 (commit `b39079e55d07845e76902e8bb6c8205a162162b6`). On Windows
  wgpu waits one second until the presentation engine lets go of an acquired image. A longer wait counted as a lost
  device, which ended the game with "could not create a rendering surface: Validation". Now the frame is skipped and
  the next one waits for the same image. Such waits can happen when a remote desktop session takes or returns the
  display.
- `skips_optimizer` in `src/dx12/shader_compilation.rs`: the pixel shaders of the ray traced reflections (those with
  `rt_shade_hit`) are compiled without DXC's optimizer on AMD adapters (vendor 0x1002, noted in `PrivateCapabilities` by
  `src/dx12/adapter.rs` and `mod.rs`); other adapters keep it. Optimized, DXC 1.10.2611 gave shaders that hung a Radeon
  RX 9070 XT at the first reflection that traced. Ours, not upstream's: carry it over, and try without it after a DXC or
  driver update.
- `create_buffer` in `src/vulkan/device.rs`: a buffer of TLAS instances is aligned to 16 bytes, as Vulkan asks
  (VUID-vkCmdBuildAccelerationStructuresKHR-pInfos-03715). A Radeon driver asks for less for the buffer itself, so the
  instance data could start at an address that is no multiple of 16. Ours: drop it once upstream does the same.
- `src/vulkan/mod.rs`: `get_unexpected_err` logs the Vulkan error code before it is turned into "Unexpected error
  variant".

Drop this copy once the workspace moves to a wgpu release that has #11000. 30.0.2 and 31.0.1 do not have it.
