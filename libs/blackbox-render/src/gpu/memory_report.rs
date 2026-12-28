//! What the device's GPU memory allocator holds, for the health history and leak checks.

use blackbox_gfx::GpuMemoryReport;

/// How many allocation labels a report names.
const LARGEST: usize = 12;

/// The allocator's totals and its biggest allocation labels; `None` where the API keeps no report.
pub(super) fn of(device: &wgpu::Device) -> Option<GpuMemoryReport> {
    let report = device.generate_allocator_report()?;
    let largest = GpuMemoryReport::group(report.allocations.iter().map(|a| (a.name.as_str(), a.size)), LARGEST);
    Some(GpuMemoryReport {
        allocated_bytes: report.total_allocated_bytes,
        reserved_bytes: report.total_reserved_bytes,
        blocks: report.blocks.len(),
        allocations: report.allocations.len(),
        largest,
    })
}

#[cfg(test)]
mod tests {
    use crate::gpu::test_support::headless;

    /// The game goes on uploading while its window is minimised and every frame is skipped.
    #[test]
    #[ignore = "needs a GPU"]
    fn uploads_of_skipped_frames_do_not_pile_up() {
        const UPLOAD: usize = 4 << 20;
        let Some(mut renderer) = headless((64, 64)) else { return };
        let buffer = renderer.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("skipped frame upload"),
            size: UPLOAD as u64,
            usage: wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bytes = vec![0; UPLOAD];
        let mut skip_frames = |count: usize| {
            for _ in 0..count {
                renderer.queue.write_buffer(&buffer, 0, &bytes);
                renderer.submit_skipped();
            }
            renderer.device.poll(wgpu::PollType::wait_indefinitely()).expect("the device is alive");
            super::of(&renderer.device).map(|report| report.allocated_bytes)
        };
        let Some(first) = skip_frames(1) else { return };
        let later = skip_frames(32).expect("the API reported before");
        assert!(later <= first + 2 * UPLOAD as u64, "{first} bytes grew to {later}");
    }
}
