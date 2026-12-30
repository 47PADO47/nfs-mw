//! Direct3D 12 command lists of our own on wgpu's queue: FidelityFX records into a raw list, which wgpu 30 does
//! not give out. A fence keeps a list and its allocator until the GPU has run them.
use windows::Win32::Foundation::HANDLE;
use windows::Win32::Graphics::Direct3D12::{
    D3D12_COMMAND_LIST_TYPE_DIRECT, D3D12_FENCE_FLAG_NONE, ID3D12CommandAllocator, ID3D12CommandList,
    ID3D12CommandQueue, ID3D12Device, ID3D12Fence, ID3D12GraphicsCommandList,
};
use windows::core::Interface;

struct Slot {
    allocator: ID3D12CommandAllocator,
    list: ID3D12GraphicsCommandList,
    serial: u64,
}

pub(super) struct Commands {
    device: ID3D12Device,
    queue: ID3D12CommandQueue,
    fence: ID3D12Fence,
    slots: [Option<Slot>; 3],
    next: usize,
    serial: u64,
}

impl Commands {
    pub(super) fn new(device: &ID3D12Device, queue: &ID3D12CommandQueue) -> windows::core::Result<Self> {
        // SAFETY: plain object creation on the live device.
        let fence = unsafe { device.CreateFence(0, D3D12_FENCE_FLAG_NONE)? };
        Ok(Self { device: device.clone(), queue: queue.clone(), fence, slots: [None, None, None], next: 0, serial: 0 })
    }

    fn wait(&self, serial: u64) -> windows::core::Result<()> {
        // SAFETY: a null event makes the call itself block until the fence reaches the value.
        unsafe {
            if self.fence.GetCompletedValue() >= serial {
                return Ok(());
            }
            self.fence.SetEventOnCompletion(serial, HANDLE::default())
        }
    }

    /// Record with `record` into a fresh list and execute it. The list is executed only if `record` succeeds.
    pub(super) fn run(
        &mut self,
        record: impl FnOnce(&ID3D12GraphicsCommandList) -> Result<(), String>,
    ) -> Result<(), String> {
        let index = self.next % self.slots.len();
        self.next = self.next.wrapping_add(1);
        let text = |e: windows::core::Error| e.to_string();
        let slot = match self.slots[index].take() {
            Some(slot) => {
                self.wait(slot.serial).map_err(text)?;
                // SAFETY: the GPU has finished with this allocator and list.
                unsafe {
                    slot.allocator.Reset().map_err(text)?;
                    slot.list.Reset(&slot.allocator, None).map_err(text)?;
                }
                slot
            }
            // SAFETY: plain object creation on the live device; a new list starts open.
            None => unsafe {
                let allocator: ID3D12CommandAllocator =
                    self.device.CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT).map_err(text)?;
                let list =
                    self.device.CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_DIRECT, &allocator, None).map_err(text)?;
                Slot { allocator, list, serial: 0 }
            },
        };
        let slot = self.slots[index].insert(slot);
        let recorded = record(&slot.list);
        // SAFETY: the list is open; it must be closed before it can be executed or reset.
        unsafe { slot.list.Close() }.map_err(text)?;
        recorded?;
        let list: ID3D12CommandList = slot.list.cast().map_err(text)?;
        self.serial += 1;
        slot.serial = self.serial;
        // SAFETY: a closed direct list on the direct queue it was made for.
        unsafe {
            self.queue.ExecuteCommandLists(&[Some(list)]);
            self.queue.Signal(&self.fence, self.serial).map_err(text)
        }
    }
}

impl Drop for Commands {
    fn drop(&mut self) {
        if let Err(error) = self.wait(self.serial) {
            log::error!("FSR 4: the GPU could not be drained: {error}");
        }
    }
}
