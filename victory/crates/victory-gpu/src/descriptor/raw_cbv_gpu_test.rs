use super::{HostHeap, constant_bytes, host};
use crate::host::transition;
use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory2, DXGI_ADAPTER_FLAG_SOFTWARE, DXGI_CREATE_FACTORY_FLAGS, IDXGIAdapter1,
    IDXGIFactory4,
};

// The translated table-CBV ABI reads the raw twin in the directly indexed
// view heap. Load4 models the four-dword raw load in emit/lower.rs::raw_dwords.
// The plain CBV also independently reads the aligned GPU-copied snapshot.
const SHADER: &str = r#"
#define RS "RootFlags(CBV_SRV_UAV_HEAP_DIRECTLY_INDEXED), RootConstants(num32BitConstants=4, b0), UAV(u0)"
cbuffer Slots : register(b0) { uint directTwin, snapshotTwin, snapshotSlot, snapshotQuads; };
struct Snapshot { uint4 quad[32]; };
RWByteAddressBuffer output : register(u0);

[RootSignature(RS)]
[numthreads(33, 1, 1)]
void main(uint3 threadId : SV_DispatchThreadID) {
    uint q = threadId.x;
    ByteAddressBuffer direct = ResourceDescriptorHeap[directTwin];
    ByteAddressBuffer copied = ResourceDescriptorHeap[snapshotTwin];
    ConstantBuffer<Snapshot> cbv = ResourceDescriptorHeap[snapshotSlot];
    output.Store4(q * 48, direct.Load4(q * 16));
    output.Store4(q * 48 + 16, copied.Load4(q * 16));
    output.Store4(q * 48 + 32, q < snapshotQuads ? cbv.quad[q] : uint4(0, 0, 0, 0));
}
"#;

fn compile_shader() -> Vec<u8> {
    let compiler = std::env::var_os("VICTORY_TEST_DXC")
        .map(std::path::PathBuf::from)
        .or_else(|| {
            std::fs::read_dir("C:/Program Files (x86)/Windows Kits/10/bin")
                .ok()?
                .flatten()
                .map(|entry| entry.path().join("x64/dxc.exe"))
                .filter(|path| path.is_file())
                .max()
        })
        .expect("install the Windows SDK's dxc or set VICTORY_TEST_DXC");
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("raw_cbv_gpu_test.hlsl");
    let object = dir.path().join("raw_cbv_gpu_test.dxil");
    std::fs::write(&source, SHADER).unwrap();
    let output = std::process::Command::new(compiler)
        .args(["-T", "cs_6_6", "-E", "main", "-Fo"])
        .arg(&object)
        .arg(&source)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "dxc failed: {}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    std::fs::read(object).unwrap()
}

fn payload_word(generation: u32, word: u32) -> u32 {
    // Includes non-float values to check all 32 bits of each lane.
    0xff81_5a02 ^ (generation << 20) ^ word.wrapping_mul(0x0001_0387)
}

fn marker_word(generation: u32, absolute_word: u32) -> u32 {
    0x3210_0000 | (generation << 16) | absolute_word
}

#[test]
#[ignore = "requires an AMD hardware GPU with raw twin heaps, the Windows SDK's dxc, and an exclusive GPU slot"]
fn hardware_raw_cbv_quads_match_gpu_snapshot_after_fence_reuse() {
    const WIDTH: u64 = 1024;
    const ROWS: usize = 33;
    const OUTPUT_BYTES: usize = ROWS * 3 * 16;
    assert!(
        victory_shader::emit::constants_raw(),
        "set VICTORY_PORT_CBV=1"
    );
    let host = host().expect("native D3D12 device");
    // SAFETY: query the adapter for the live Victory device.
    unsafe {
        let factory: IDXGIFactory4 = CreateDXGIFactory2(DXGI_CREATE_FACTORY_FLAGS(0)).unwrap();
        let adapter: IDXGIAdapter1 = factory
            .EnumAdapterByLuid(host.device.GetAdapterLuid())
            .unwrap();
        let desc = adapter.GetDesc1().unwrap();
        let end = desc
            .Description
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(desc.Description.len());
        println!(
            "adapter={} pci={:04x}:{:04x}",
            String::from_utf16_lossy(&desc.Description[..end]),
            desc.VendorId,
            desc.DeviceId
        );
        assert_eq!(desc.VendorId, 0x1002, "expected native AMD hardware");
        assert_eq!(
            desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32,
            0,
            "expected a hardware adapter"
        );
    }
    if let Some(reason) = crate::pipeline::host::runtime_refuses(
        D3D12_ROOT_SIGNATURE_FLAG_CBV_SRV_UAV_HEAP_DIRECTLY_INDEXED,
    ) {
        panic!(
            "D3D12 rejected directly indexed heaps: {reason}. On Windows 10, stage the Agility SDK \
             in the Cargo profile before building and run the test from the profile's deps directory."
        );
    }
    let heap = HostHeap::new(false, 2).expect("native view heap");
    let direct_slot = heap.dynamic(2).expect("two dynamic table slots");
    let snapshot_slot = direct_slot + 1;
    let twin_base = victory_shader::emit::raw_views();
    assert_ne!(twin_base, 0, "native view heap must have raw twins");
    let code = compile_shader();
    let read = host.read_back_buffer(OUTPUT_BYTES as u64).unwrap();
    let output = host.uav_buffer(OUTPUT_BYTES as u64).unwrap();
    let source = host.uav_buffer(WIDTH).unwrap();
    let snapshot = host.uav_buffer(WIDTH).unwrap();
    let (upload, upload_ptr) = host.upload_buffer(2 * WIDTH).unwrap();

    // SAFETY: resources outlive every submission. The upload and descriptors
    // are reused only after Host::execute waits for the preceding GPU fence.
    unsafe {
        let root: ID3D12RootSignature = host.device.CreateRootSignature(0, &code).unwrap();
        let mut pipeline_desc = D3D12_COMPUTE_PIPELINE_STATE_DESC {
            pRootSignature: std::mem::ManuallyDrop::new(Some(root.clone())),
            CS: D3D12_SHADER_BYTECODE {
                pShaderBytecode: code.as_ptr().cast(),
                BytecodeLength: code.len(),
            },
            ..Default::default()
        };
        let pipeline = host.device.CreateComputePipelineState(&pipeline_desc);
        std::mem::ManuallyDrop::drop(&mut pipeline_desc.pRootSignature);
        let pipeline: ID3D12PipelineState = pipeline.unwrap_or_else(|error| {
            let detail = host.log_messages().unwrap_or_else(|| {
                "enable VICTORY_D3D12_DEBUG=1 in a diagnostics build for debug layer output".into()
            });
            panic!("create the SM 6.6 test pipeline: {error}. {detail}");
        });

        let base = source.GetGPUVirtualAddress();
        let snapshot_base = snapshot.GetGPUVirtualAddress();
        for (generation, offset, size) in [(1, 16, 32), (2, 48, 480), (3, 48, 480)] {
            let rounded = constant_bytes(size);
            let va = base + offset;
            assert_eq!(va % 16, 0);
            assert_ne!(va % 256, 0);
            assert_eq!(snapshot_base % 256, 0);
            for absolute in 0..WIDTH as u32 / 4 {
                let relative = absolute.wrapping_sub(offset as u32 / 4);
                let word = if relative < size / 4 {
                    payload_word(generation, relative)
                } else {
                    marker_word(generation, absolute)
                };
                upload_ptr.cast::<u32>().add(absolute as usize).write(word);
                upload_ptr
                    .add(WIDTH as usize)
                    .cast::<u32>()
                    .add(absolute as usize)
                    .write(0xdead_beef);
            }
            assert!(heap.constant_raw_at_known(direct_slot, &source, va, offset, WIDTH, size));
            heap.constant_at_known(snapshot_slot, &snapshot, snapshot_base, 0, size);
            let list = host.new_list().unwrap();
            let cmds = &list.list;
            let common = D3D12_RESOURCE_STATE_COMMON;
            let copy_dest = D3D12_RESOURCE_STATE_COPY_DEST;
            let copy_source = D3D12_RESOURCE_STATE_COPY_SOURCE;
            let shader_read = D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE;
            let constant_read = D3D12_RESOURCE_STATE_VERTEX_AND_CONSTANT_BUFFER;
            let uav = D3D12_RESOURCE_STATE_UNORDERED_ACCESS;
            cmds.ResourceBarrier(&[
                transition(&source, common, copy_dest),
                transition(&snapshot, common, copy_dest),
                transition(&output, common, uav),
            ]);
            cmds.CopyBufferRegion(&source, 0, &upload, 0, WIDTH);
            // Give the snapshot padding a deliberately different value.
            let padding_start = u64::from(size);
            cmds.CopyBufferRegion(
                &snapshot,
                padding_start,
                &upload,
                WIDTH + padding_start,
                WIDTH - padding_start,
            );
            cmds.ResourceBarrier(&[transition(&source, copy_dest, copy_source | shader_read)]);
            cmds.CopyBufferRegion(&snapshot, 0, &source, offset, u64::from(size));
            cmds.ResourceBarrier(&[transition(
                &snapshot,
                copy_dest,
                constant_read | shader_read,
            )]);

            let slots = [
                twin_base + direct_slot,
                twin_base + snapshot_slot,
                snapshot_slot,
                rounded / 16,
            ];
            cmds.SetDescriptorHeaps(&[Some(heap.heap.clone())]);
            cmds.SetComputeRootSignature(&root);
            cmds.SetPipelineState(&pipeline);
            cmds.SetComputeRoot32BitConstants(0, slots.len() as u32, slots.as_ptr().cast(), 0);
            cmds.SetComputeRootUnorderedAccessView(1, output.GetGPUVirtualAddress());
            cmds.Dispatch(1, 1, 1);
            cmds.ResourceBarrier(&[transition(&output, uav, copy_source)]);
            cmds.CopyBufferRegion(&read, 0, &output, 0, OUTPUT_BYTES as u64);
            cmds.ResourceBarrier(&[
                transition(&output, copy_source, common),
                transition(&source, copy_source | shader_read, common),
                transition(&snapshot, constant_read | shader_read, common),
            ]);
            list.close();
            host.execute(&[&list]);
            host.device.GetDeviceRemovedReason().unwrap();
            let mut mapped = std::ptr::null_mut();
            read.Map(
                0,
                Some(&D3D12_RANGE {
                    Begin: 0,
                    End: OUTPUT_BYTES,
                }),
                Some(&mut mapped),
            )
            .unwrap();
            let data = std::slice::from_raw_parts(mapped.cast::<u32>(), OUTPUT_BYTES / 4).to_vec();
            read.Unmap(0, Some(&D3D12_RANGE { Begin: 0, End: 0 }));

            for quad in 0..ROWS {
                for lane in 0..4 {
                    let word = (quad * 4 + lane) as u32;
                    let want = if word < size / 4 {
                        [payload_word(generation, word); 3]
                    } else if word < rounded / 4 {
                        [
                            marker_word(generation, offset as u32 / 4 + word),
                            0xdead_beef,
                            0xdead_beef,
                        ]
                    } else {
                        [0, 0, 0]
                    };
                    let at = quad * 12 + lane;
                    assert_eq!(
                        [data[at], data[at + 4], data[at + 8]],
                        want,
                        "generation {generation}, offset {offset}, size {size}, quad {quad}, lane {lane} (direct raw, snapshot raw, snapshot CBV)"
                    );
                }
            }
            println!(
                "generation={generation} offset={offset} va={va:#x} logical_bytes={size} descriptor_bytes={rounded} checked_words={}",
                data.len()
            );
        }
    }
}
