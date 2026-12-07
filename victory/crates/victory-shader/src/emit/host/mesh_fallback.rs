//! Execute a lowered guest mesh shader and rasterize its output on the same
//! direct command list. Neither the raster pass nor its indices use a mesh PSO.

use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_R32_UINT, DXGI_SAMPLE_DESC};

use super::{Draw, Host, SigElement, err, transition};
use crate::emit::bitcode::{Attr, Term};
use crate::emit::shader::Shader;
use crate::emit::{
    HostShader, MESH_FALLBACK_OUTPUT_SLOT, MeshFallback, position_only_mesh_raster_vs,
};

const COLOR: [f32; 4] = [0.25, 0.5, 0.75, 1.0];
const TILE_SIZE: u32 = 8;
const TILES_PER_ROW: u32 = 8;

fn trace_dxil(stage: &str, dxil: &[u8]) -> Result<(), String> {
    use crate::emit::validator::Validator;

    match Validator::load(Validator::default_path().as_deref()) {
        Ok(mut validator) => {
            eprintln!("mesh fallback fixture: validate {stage} DXIL");
            validator.validate(&mut dxil.to_vec())?;
            eprintln!("mesh fallback fixture: {stage} DXIL validated");
        }
        Err(error) => eprintln!("mesh fallback fixture: DXIL validator unavailable: {error}"),
    }
    Ok(())
}

impl Host {
    /// Returns the RGBA32F target and the raw output words from one lowered
    /// guest mesh group. The fixture uses no guest resource descriptors.
    pub(crate) fn draw_mesh_fallback(
        &self,
        fallback: &MeshFallback,
        constants: &[u32],
    ) -> Result<(Vec<[f32; 4]>, Vec<u32>), String> {
        self.draw_mesh_fallback_groups(fallback, constants, 1)
    }

    /// Returns the raster target and consecutive raw output blocks for the
    /// requested one-dimensional guest dispatch. Each group's indexed draw
    /// has its own 8x8 tile, in row-major order with up to 8 tiles per row.
    pub(crate) fn draw_mesh_fallback_groups(
        &self,
        fallback: &MeshFallback,
        constants: &[u32],
        groups: u32,
    ) -> Result<(Vec<[f32; 4]>, Vec<u32>), String> {
        self.draw_mesh_fallback_impl(fallback, constants, groups, false, None)
    }

    /// Uses the same vertex shader and single instanced draw as the runtime.
    pub(crate) fn draw_mesh_fallback_pulled(
        &self,
        fallback: &MeshFallback,
        constants: &[u32],
        groups: u32,
    ) -> Result<(Vec<[f32; 4]>, Vec<u32>), String> {
        self.draw_mesh_fallback_impl(fallback, constants, groups, true, None)
    }

    /// Uses the runtime's raster path and one guest raw root SRV.
    pub(crate) fn draw_mesh_fallback_with_root_srv(
        &self,
        fallback: &MeshFallback,
        slot: u8,
        data: &[u32],
    ) -> Result<(Vec<[f32; 4]>, Vec<u32>), String> {
        let constants = vec![0; fallback.compute.user_data_dwords() as usize];
        self.draw_mesh_fallback_impl(fallback, &constants, 1, true, Some((slot, data)))
    }

    fn draw_mesh_fallback_impl(
        &self,
        fallback: &MeshFallback,
        constants: &[u32],
        groups: u32,
        pulling: bool,
        input: Option<(u8, &[u32])>,
    ) -> Result<(Vec<[f32; 4]>, Vec<u32>), String> {
        let trace = std::env::var_os("VICTORY_MESH_FIXTURE_TRACE").is_some();
        let run = Run::new(self, fallback, constants, groups, pulling, input)?;
        if trace {
            eprintln!("mesh fallback fixture: scratch resources allocated");
        }
        let (vs, ps) = raster_shaders();
        let (root, vs) = if pulling {
            if trace {
                eprintln!("mesh fallback fixture: emit vertex pulling DXIL");
            }
            let shader = HostShader {
                stage: crate::HwStage::Vs,
                dxil: position_only_mesh_raster_vs(Some(&ps), run.index_offset, run.group_stride)
                    .map_err(|error| error.to_string())?,
                user_data: Vec::new(),
                samplers: Vec::new(),
                static_samplers: Vec::new(),
                root_cbvs: Vec::new(),
                root_srvs: vec![MESH_FALLBACK_OUTPUT_SLOT],
                root_uavs: Vec::new(),
                root_indexed_views: Vec::new(),
            };
            if trace {
                trace_dxil("vertex pulling", &shader.dxil)?;
                eprintln!("mesh fallback fixture: create vertex pulling root signature");
            }
            (
                self.root_signature_for(&[(&shader, D3D12_SHADER_VISIBILITY_VERTEX)])?,
                shader.dxil,
            )
        } else {
            (self.root_signature_for(&[])?, vs)
        };
        if trace {
            eprintln!("mesh fallback fixture: create graphics PSO");
        }
        let pso = self.pipeline_with(&root, &vs, &ps)?;
        if trace {
            eprintln!("mesh fallback fixture: submit compute and graphics list");
        }
        let pixels = self.draw_impl(
            &root,
            &pso,
            &Draw {
                roots: Vec::new(),
                textures: &[],
                samplers: &[],
                vertices: &[],
                stride: 0,
                size: run.target_size(),
                mesh_groups: 0,
            },
            Some(&run),
        )?;
        if trace {
            eprintln!("mesh fallback fixture: map scratch readback");
        }
        // SAFETY: draw_impl waited for the fence after Run::draw's copy.
        let words = unsafe { run.read_output()? };
        Ok((pixels, words))
    }
}

pub(super) struct Run {
    scratch: ID3D12Resource,
    readback: ID3D12Resource,
    compute_root: ID3D12RootSignature,
    compute_pso: ID3D12PipelineState,
    constants: Vec<u32>,
    index_offset: u32,
    group_stride: u32,
    groups: u32,
    total_bytes: u32,
    pulling: bool,
    input: Option<(u32, ID3D12Resource)>,
    output_param: u32,
}

impl Run {
    fn new(
        host: &Host,
        fallback: &MeshFallback,
        constants: &[u32],
        groups: u32,
        pulling: bool,
        input: Option<(u8, &[u32])>,
    ) -> Result<Self, String> {
        let cs = &fallback.compute;
        let input_slot = input.map(|(slot, _)| slot);
        if !cs.root_cbvs.is_empty()
            || !cs.root_srvs.iter().copied().eq(input_slot)
            || cs.root_uavs != [MESH_FALLBACK_OUTPUT_SLOT]
            || cs.user_data_dwords() as usize != constants.len()
        {
            return Err("mesh fixture has unexpected root bindings".into());
        }
        let index_offset = u32::try_from(fallback.index_offset()).map_err(|e| e.to_string())?;
        let group_stride = u32::try_from(fallback.output_bytes()).map_err(|e| e.to_string())?;
        let total_bytes = fallback
            .output_bytes_for_groups(groups)
            .and_then(|bytes| u32::try_from(bytes).ok())
            .ok_or_else(|| format!("mesh fixture cannot allocate output for {groups} groups"))?;
        if index_offset == 0 || group_stride <= index_offset {
            return Err("mesh fixture has empty vertex or index output".into());
        }
        let buffer = |heap, flags, state, size| -> Result<ID3D12Resource, String> {
            let mut resource = None;
            // SAFETY: the descriptions and output pointer live through the call.
            unsafe {
                host.device.CreateCommittedResource(
                    &D3D12_HEAP_PROPERTIES {
                        Type: heap,
                        ..Default::default()
                    },
                    D3D12_HEAP_FLAG_NONE,
                    &D3D12_RESOURCE_DESC {
                        Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
                        Width: size,
                        Height: 1,
                        DepthOrArraySize: 1,
                        MipLevels: 1,
                        SampleDesc: DXGI_SAMPLE_DESC {
                            Count: 1,
                            Quality: 0,
                        },
                        Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
                        Flags: flags,
                        ..Default::default()
                    },
                    state,
                    None,
                    &mut resource,
                )
            }
            .map_err(err)?;
            resource.ok_or_else(|| "no mesh output buffer".into())
        };
        let (compute_root, compute_pso) = if std::env::var_os("VICTORY_MESH_FIXTURE_TRACE").is_some() {
            trace_dxil("compute", &cs.dxil)?;
            eprintln!("mesh fallback fixture: create compute root signature");
            let root = host.root_signature_for(&[(cs, D3D12_SHADER_VISIBILITY_ALL)])?;
            eprintln!("mesh fallback fixture: create compute PSO");
            let pso = host.compute_pipeline_with(&root, &cs.dxil)?;
            eprintln!("mesh fallback fixture: compute PSO created");
            (root, pso)
        } else {
            host.compute_pipeline(cs)?
        };
        let scratch = buffer(
            D3D12_HEAP_TYPE_DEFAULT,
            D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS,
            D3D12_RESOURCE_STATE_UNORDERED_ACCESS,
            u64::from(total_bytes),
        )?;
        let readback = buffer(
            D3D12_HEAP_TYPE_READBACK,
            D3D12_RESOURCE_FLAG_NONE,
            D3D12_RESOURCE_STATE_COPY_DEST,
            u64::from(total_bytes),
        )?;
        let srv_first = input_slot.is_some_and(|slot| slot <= MESH_FALLBACK_OUTPUT_SLOT);
        let output_param = if srv_first { 2 } else { 1 };
        let input = if let Some((_, words)) = input {
            let resource = buffer(
                D3D12_HEAP_TYPE_UPLOAD,
                D3D12_RESOURCE_FLAG_NONE,
                D3D12_RESOURCE_STATE_GENERIC_READ,
                (size_of_val(words) as u64).max(16),
            )?;
            // SAFETY: the upload buffer holds all the input words.
            unsafe {
                let mut data = std::ptr::null_mut();
                resource.Map(0, None, Some(&mut data)).map_err(err)?;
                if data.is_null() {
                    resource.Unmap(0, None);
                    return Err("mesh input upload did not map".into());
                }
                std::ptr::copy_nonoverlapping(words.as_ptr(), data.cast::<u32>(), words.len());
                resource.Unmap(0, None);
            }
            Some((if srv_first { 1 } else { 2 }, resource))
        } else {
            None
        };
        let constants = if constants.is_empty() {
            vec![0]
        } else {
            constants.to_vec()
        };
        Ok(Self {
            scratch,
            readback,
            compute_root,
            compute_pso,
            constants,
            index_offset,
            group_stride,
            groups,
            total_bytes,
            pulling,
            input,
            output_param,
        })
    }

    const RASTER_STATE: D3D12_RESOURCE_STATES = D3D12_RESOURCE_STATES(
        D3D12_RESOURCE_STATE_VERTEX_AND_CONSTANT_BUFFER.0 | D3D12_RESOURCE_STATE_INDEX_BUFFER.0,
    );

    fn target_size(&self) -> (u32, u32) {
        if self.pulling {
            return (TILE_SIZE, TILE_SIZE);
        }
        let columns = self.groups.min(TILES_PER_ROW);
        (
            columns * TILE_SIZE,
            self.groups.div_ceil(columns) * TILE_SIZE,
        )
    }

    fn raster_state(&self) -> D3D12_RESOURCE_STATES {
        if self.pulling {
            D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE
        } else {
            Self::RASTER_STATE
        }
    }

    pub(super) fn dispatch(&self, list: &ID3D12GraphicsCommandList) {
        // SAFETY: the list is open, the caller bound the heaps, and the
        // scratch buffer is large enough for the fixture's declared output.
        unsafe {
            list.SetPipelineState(&self.compute_pso);
            list.SetComputeRootSignature(&self.compute_root);
            list.SetComputeRoot32BitConstants(
                0,
                self.constants.len() as u32,
                self.constants.as_ptr().cast(),
                0,
            );
            if let Some((param, resource)) = &self.input {
                list.SetComputeRootShaderResourceView(*param, resource.GetGPUVirtualAddress());
            }
            list.SetComputeRootUnorderedAccessView(
                self.output_param,
                self.scratch.GetGPUVirtualAddress(),
            );
            list.Dispatch(self.groups, 1, 1);
            list.ResourceBarrier(&[transition(
                &self.scratch,
                D3D12_RESOURCE_STATE_UNORDERED_ACCESS,
                self.raster_state(),
            )]);
        }
    }

    pub(super) fn draw(&self, list: &ID3D12GraphicsCommandList) {
        // SAFETY: the list is open with the fixture's graphics pipeline and
        // target bound. The draw reads the producer's vertex and index slices.
        unsafe {
            let gpu = self.scratch.GetGPUVirtualAddress();
            let index_bytes = self.group_stride - self.index_offset;
            if self.pulling {
                // root_signature_for puts the fixture's constants before the SRV.
                list.SetGraphicsRootShaderResourceView(1, gpu);
                list.DrawInstanced(index_bytes / 4, self.groups, 0, 0);
            }
            let tiles = if self.pulling { 0 } else { self.groups };
            for group in 0..tiles {
                let left = (group % TILES_PER_ROW) * TILE_SIZE;
                let top = (group / TILES_PER_ROW) * TILE_SIZE;
                list.RSSetViewports(&[D3D12_VIEWPORT {
                    TopLeftX: left as f32,
                    TopLeftY: top as f32,
                    Width: TILE_SIZE as f32,
                    Height: TILE_SIZE as f32,
                    MaxDepth: 1.0,
                    ..Default::default()
                }]);
                list.RSSetScissorRects(&[RECT {
                    left: left as i32,
                    top: top as i32,
                    right: (left + TILE_SIZE) as i32,
                    bottom: (top + TILE_SIZE) as i32,
                }]);
                let base = gpu + u64::from(group) * u64::from(self.group_stride);
                list.IASetVertexBuffers(
                    0,
                    Some(&[D3D12_VERTEX_BUFFER_VIEW {
                        BufferLocation: base,
                        SizeInBytes: self.index_offset,
                        StrideInBytes: 16,
                    }]),
                );
                list.IASetIndexBuffer(Some(&D3D12_INDEX_BUFFER_VIEW {
                    BufferLocation: base + u64::from(self.index_offset),
                    SizeInBytes: index_bytes,
                    Format: DXGI_FORMAT_R32_UINT,
                }));
                list.DrawIndexedInstanced(index_bytes / 4, 1, 0, 0, 0);
            }
            list.ResourceBarrier(&[transition(
                &self.scratch,
                self.raster_state(),
                D3D12_RESOURCE_STATE_COPY_SOURCE,
            )]);
            list.CopyBufferRegion(
                &self.readback,
                0,
                &self.scratch,
                0,
                u64::from(self.total_bytes),
            );
        }
    }

    /// The command list copying scratch to readback must have completed.
    unsafe fn read_output(&self) -> Result<Vec<u32>, String> {
        // SAFETY: readback has the full output and the caller waited for it.
        unsafe {
            let mut data = std::ptr::null_mut();
            self.readback.Map(0, None, Some(&mut data)).map_err(err)?;
            if data.is_null() {
                self.readback.Unmap(0, None);
                return Err("mesh output readback did not map".into());
            }
            let result =
                std::slice::from_raw_parts(data.cast::<u32>(), (self.total_bytes / 4) as usize)
                    .to_vec();
            self.readback.Unmap(0, None);
            Ok(result)
        }
    }
}

fn raster_shaders() -> (Vec<u8>, Vec<u8>) {
    let element = |name: &str, kind, interp| SigElement {
        name: name.into(),
        index: 0,
        kind,
        comp: 9,
        interp,
        row: Some(0),
        col: 0,
        cols: 4,
        usage: 15,
        half: false,
    };
    let mut vs = Shader::new(false);
    vs.inputs = vec![element("POSITION", 0, 0)];
    vs.outputs = vec![element("SV_Position", 3, 4)];
    for col in 0..4 {
        let input = [vs.m.i32(0), vs.m.i32(0), vs.m.i8(col), vs.m.undef(vs.t.i32)];
        let value = vs.op(
            vs.entry,
            "loadInput.f32",
            Attr::ReadNone,
            vs.t.f32,
            4,
            &input,
        );
        let output = [vs.m.i32(0), vs.m.i32(0), vs.m.i8(col), value];
        vs.op(
            vs.entry,
            "storeOutput.f32",
            Attr::NoUnwind,
            vs.t.void,
            5,
            &output,
        );
    }
    vs.m.terminate(vs.entry, Term::Ret);
    let mut ps = Shader::new(true);
    ps.outputs = vec![element("SV_Target", 16, 0)];
    for (col, value) in COLOR.into_iter().enumerate() {
        let output = [
            ps.m.i32(0),
            ps.m.i32(0),
            ps.m.i8(col as u8),
            ps.m.f32(value.to_bits()),
        ];
        ps.op(
            ps.entry,
            "storeOutput.f32",
            Attr::NoUnwind,
            ps.t.void,
            5,
            &output,
        );
    }
    ps.m.terminate(ps.entry, Term::Ret);
    (vs.finish(), ps.finish())
}
