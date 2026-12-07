use std::sync::{Arc, OnceLock};

use victory_shader::HwStage;
use victory_shader::emit::{MeshFallback, position_only_mesh_raster_vs, translate_mesh_expansion, translate_mesh_fallback};
use windows::Win32::Graphics::Direct3D12::*;

use super::{
    GraphicsState, HostPipeline, MeshBinding, RootBindings, Shader, Translated,
    graphics_depth_bounds_pipeline, host_blend, pipeline_root, refuse,
};
use crate::host::Host;
use crate::pipeline::library;

/// The GPU-generated positions and indices are private to these two passes.
/// The producer keeps the original mesh shader's guest resource bindings.
pub(crate) struct MeshFallbackPipeline {
    pub(crate) producer: HostPipeline,
    pub(crate) producer_output: u32,
    pub(crate) raster_input: u32,
    pub(crate) vertices_per_group: u32,
    group_stride: u64,
}

impl MeshFallbackPipeline {
    /// Reserve a bounded list-local buffer for a count the GPU will read later.
    pub(crate) fn indirect_capacity(&self) -> u32 {
        ((4u64 << 20) / self.group_stride).min(u64::from(MeshFallback::MAX_GROUPS)) as u32
    }

    pub(crate) fn output_bytes(&self, groups: u32) -> Option<u64> {
        if !(1..=MeshFallback::MAX_GROUPS).contains(&groups) {
            return None;
        }
        self.group_stride.checked_mul(u64::from(groups))
    }
}

fn supported(host: &Host) -> bool {
    static SUPPORTED: OnceLock<bool> = OnceLock::new();
    *SUPPORTED.get_or_init(|| {
        let mut sm = D3D12_FEATURE_DATA_SHADER_MODEL {
            HighestShaderModel: D3D_SHADER_MODEL_6_6,
        };
        let mut options = D3D12_FEATURE_DATA_D3D12_OPTIONS::default();
        let mut mesh = D3D12_FEATURE_DATA_D3D12_OPTIONS7::default();
        // SAFETY: each query receives its matching output structure and size.
        unsafe {
            host.device
                .CheckFeatureSupport(
                    D3D12_FEATURE_D3D12_OPTIONS7,
                    (&raw mut mesh).cast(),
                    size_of_val(&mesh) as u32,
                )
                .is_ok()
                && mesh.MeshShaderTier == D3D12_MESH_SHADER_TIER_NOT_SUPPORTED
                && host
                    .device
                    .CheckFeatureSupport(
                        D3D12_FEATURE_SHADER_MODEL,
                        (&raw mut sm).cast(),
                        size_of_val(&sm) as u32,
                    )
                    .is_ok()
                && sm.HighestShaderModel.0 >= D3D_SHADER_MODEL_6_6.0
                && host
                    .device
                    .CheckFeatureSupport(
                        D3D12_FEATURE_D3D12_OPTIONS,
                        (&raw mut options).cast(),
                        size_of_val(&options) as u32,
                    )
                    .is_ok()
                && options.ResourceBindingTier == D3D12_RESOURCE_BINDING_TIER_3
        }
    })
}

pub(super) fn build(
    host: &Host,
    shaders: &[Arc<Shader>],
    mesh: &Arc<Shader>,
    pixel: Option<&Arc<Shader>>,
    g: &GraphicsState,
) -> Option<HostPipeline> {
    if !supported(host) {
        return refuse(
            "mesh fallback requires shader model 6.6 and resource binding tier 3",
            shaders,
        );
    }
    if g.depth_bounds && !host.depth_bounds() {
        return refuse(
            "mesh fallback requires the title's depth bounds test",
            shaders,
        );
    }
    crate::descriptor::host::probe_view_limit();
    let pixel_dxil = match pixel {
        Some(shader) => Some(shader.translated()?.host.dxil.as_slice()),
        None => None,
    };
    let position_only = || {
        let lowered = translate_mesh_fallback(&mesh.container).ok()?;
        let stride = lowered.output_bytes();
        let index = u32::try_from(lowered.index_offset()).ok()?;
        let vertices = lowered.max_primitives.checked_mul(3)?;
        let vs = position_only_mesh_raster_vs(pixel_dxil, index, u32::try_from(stride).ok()?).ok()?;
        Some((lowered.compute, vs, stride, vertices))
    };
    let (compute_shader, vs, group_stride, vertices_per_group, layout) = match position_only() {
        Some((cs, vs, stride, vertices)) => (cs, vs, stride, vertices, "position-only"),
        None => match translate_mesh_expansion(&mesh.container) {
            Ok(expanded) => (expanded.compute, expanded.vertex.dxil, u64::from(expanded.bytes_per_group), expanded.vertices_per_group, "expanded"),
            Err(error) => {
                tracing::debug!(shader = %mesh.hash, %error, "mesh expansion translation refused");
                return refuse("unsupported mesh exports or resource bindings", shaders);
            }
        },
    };
    let native = mesh
        .programs()?
        .into_iter()
        .find(|p| p.stage == HwStage::Ms)?;
    if crate::pipeline::stores(&native) {
        return refuse(
            "mesh fallback is limited to read-only guest resources",
            shaders,
        );
    }
    let tables = crate::draw::TablePlan::new(&native.used, &compute_shader.root_indexed_views);
    let producer = Shader::from_translated(
        mesh,
        Translated {
            host: compute_shader,
            threads: None,
            used: native.used,
            tables,
            stores: false,
            stores_by_address: false,
            picks: Default::default(),
        },
    );

    let producer_stages = [(&producer, D3D12_SHADER_VISIBILITY_ALL)];
    let RootBindings {
        root,
        blob,
        stages,
        mesh_output_param,
    } = pipeline_root(host, shaders, &producer_stages, true, MeshBinding::Produce)?;
    let producer_output = mesh_output_param?;
    let compute = &producer.translated()?.host.dxil;
    let producer_name = library::name("mesh fallback compute", &blob, &[compute], "");
    let desc = D3D12_COMPUTE_PIPELINE_STATE_DESC {
        // SAFETY: a borrowed root signature held through PSO creation.
        pRootSignature: unsafe { std::mem::transmute_copy(&root) },
        CS: bytecode(compute),
        ..Default::default()
    };
    let pso = library::pipeline(
        &producer_name,
        // SAFETY: the descriptor's shader and root live through PSO creation.
        |library, name| unsafe { library.LoadComputePipeline(name, &desc) },
        // SAFETY: as above.
        || unsafe { host.device.CreateComputePipelineState(&desc) },
    )
    .map_err(|error| tracing::warn!(?shaders, %error, "mesh fallback producer PSO refused"))
    .ok()?;
    let producer = HostPipeline {
        compute: true,
        mesh: false,
        mesh_fallback: None,
        requires_depth_target: false,
        pso,
        root,
        stages,
        name: format!("mesh fallback producer {mesh:?}"),
        slots: 0,
        inputs: Vec::new(),
        rects: false,
        state: String::new(),
    };

    let raster_stages: Vec<_> = pixel
        .into_iter()
        .map(|ps| (ps, D3D12_SHADER_VISIBILITY_PIXEL))
        .collect();
    let RootBindings {
        root,
        blob,
        stages,
        mesh_output_param,
    } = pipeline_root(host, shaders, &raster_stages, false, MeshBinding::Raster)?;
    let raster_input = mesh_output_param?;
    let pixel_bytes = pixel_dxil.unwrap_or_default();
    let state = g.describe();
    let corner_components = if victory_shader::emit::host_corner_gs() && pixel_dxil.is_some() {
        victory_shader::emit::barycentric_corner_components(pixel_bytes)
            .map_err(|error| tracing::warn!(%error, ?shaders, "mesh raster pixel corner signature refused"))
            .ok()?
    } else {
        0
    };
    let bary_gs = if !victory_shader::emit::host_barycentrics() && pixel_dxil.is_some() {
        victory_shader::emit::barycentric_gs(&vs, pixel_bytes)
            .map_err(|error| tracing::warn!(%error, ?shaders, corner_components, "mesh raster barycentric stage refused")).ok()?
    } else {
        None
    };
    if corner_components > 0 && bary_gs.is_none() {
        return refuse("mesh pixel corner inputs require a triangle geometry stage", shaders);
    }
    let geometry_stage = match (bary_gs.is_some(), corner_components) {
        (false, _) => "none",
        (true, 0) => "weights",
        (true, _) => "corners",
    };
    let raster_name = match &bary_gs {
        Some(gs) => library::name("mesh fallback raster with barycentrics", &blob, &[&vs, pixel_bytes, gs], &state),
        None => library::name("mesh fallback raster", &blob, &[&vs, pixel_bytes], &state),
    };
    let desc = D3D12_GRAPHICS_PIPELINE_STATE_DESC {
        // SAFETY: a borrowed root signature held through PSO creation.
        pRootSignature: unsafe { std::mem::transmute_copy(&root) },
        VS: bytecode(&vs),
        GS: bary_gs.as_deref().map_or_else(D3D12_SHADER_BYTECODE::default, bytecode),
        PS: pixel_dxil.map_or_else(D3D12_SHADER_BYTECODE::default, bytecode),
        BlendState: host_blend(&g.blend, &g.targets),
        SampleMask: g.sample_mask,
        RasterizerState: g.rasterizer,
        DepthStencilState: g.depth,
        PrimitiveTopologyType: D3D12_PRIMITIVE_TOPOLOGY_TYPE_TRIANGLE,
        NumRenderTargets: g.targets.NumRenderTargets,
        RTVFormats: g.targets.RTFormats,
        DSVFormat: g.depth_format,
        SampleDesc: g.samples,
        ..Default::default()
    };
    let made = if g.depth_bounds {
        graphics_depth_bounds_pipeline(&host.device, &root, &desc, g.depth1(), &raster_name)
    } else {
        library::pipeline(
            &raster_name,
            // SAFETY: the descriptor's shader code and root signature live through creation.
            |library, name| unsafe { library.LoadGraphicsPipeline(name, &desc) },
            // SAFETY: as above.
            || unsafe { host.device.CreateGraphicsPipelineState(&desc) },
        )
    };
    let pso = made
        .map_err(|error| tracing::warn!(?shaders, %error, geometry_stage, corner_components, "mesh fallback raster PSO refused"))
        .ok()?;
    tracing::info!(?shaders, layout, barycentric_gs = bary_gs.is_some(), geometry_stage, corner_components, "host mesh fallback pipeline");
    Some(HostPipeline {
        compute: false,
        mesh: true,
        mesh_fallback: Some(Box::new(MeshFallbackPipeline {
            producer,
            producer_output,
            raster_input,
            vertices_per_group,
            group_stride,
        })),
        requires_depth_target: g.requires_depth_target(),
        pso,
        root,
        stages,
        name: format!("mesh fallback raster {shaders:?}"),
        slots: 0,
        inputs: Vec::new(),
        rects: false,
        state,
    })
}

fn bytecode(bytes: &[u8]) -> D3D12_SHADER_BYTECODE {
    D3D12_SHADER_BYTECODE {
        pShaderBytecode: bytes.as_ptr().cast(),
        BytecodeLength: bytes.len(),
    }
}
