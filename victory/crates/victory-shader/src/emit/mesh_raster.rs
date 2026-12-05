//! Vertex pulling for the position-only mesh fallback. One instance reads
//! each mesh group's positions and local triangle indices.

use super::bitcode::{Attr, Bin, Cast, Term, pred};
use super::container::SigElement;
use super::shader::Shader;
use super::{MESH_FALLBACK_OUTPUT_SLOT, signature};
use crate::ShaderError;
use crate::dxbc::{Container, FourCC};

/// A vertex shader for the fallback's group layout. Binds a raw SRV in
/// `ROOT_CBV_SPACE` at `MESH_FALLBACK_OUTPUT_SLOT`. The pixel shader may read
/// clip position only. Other inputs require additional mesh exports.
pub fn position_only_mesh_raster_vs(
    pixel_dxil: Option<&[u8]>,
    index_offset: u32,
    group_stride: u32,
) -> Result<Vec<u8>, ShaderError> {
    let unsupported = |what| ShaderError::Unsupported { offset: 0, what };
    if index_offset == 0
        || !index_offset.is_multiple_of(16)
        || group_stride <= index_offset
        || !(group_stride - index_offset).is_multiple_of(12)
    {
        return Err(unsupported("an invalid position-only mesh raster layout"));
    }
    let position_row = if let Some(dxil) = pixel_dxil {
        let container = Container::parse(dxil)?;
        let part = container.part(FourCC::ISG1).ok_or_else(|| {
            unsupported("a mesh fallback pixel shader without a host input signature")
        })?;
        let inputs = signature(part.data)?;
        match inputs.as_slice() {
            [] => 0,
            [input] if input.kind == 3 && input.index == 0 && input.comp == 9 && !input.half => {
                input.row.ok_or_else(|| {
                    unsupported("a mesh fallback pixel position without a register")
                })?
            }
            _ => {
                return Err(unsupported(
                    "mesh fallback pixel inputs other than position",
                ));
            }
        }
    } else {
        0
    };

    let element = |name: &str, kind, comp, interp, row, cols| SigElement {
        name: name.into(),
        index: 0,
        kind,
        comp,
        interp,
        row: Some(row),
        col: 0,
        cols,
        usage: (1 << cols) - 1,
        half: false,
    };
    let mut s = Shader::new(false);
    s.inputs = vec![
        element("SV_VertexID", 1, 5, 0, 0, 1),
        element("SV_InstanceID", 2, 5, 0, 1, 1),
    ];
    s.outputs = vec![element("SV_Position", 3, 9, 4, position_row, 4)];
    let b = s.entry;
    let input = |s: &mut Shader, id| {
        let args = [s.m.i32(id), s.m.i32(0), s.m.i8(0), s.m.undef(s.t.i32)];
        s.op(b, "loadInput.i32", Attr::ReadNone, s.t.i32, 4, &args)
    };
    let vertex = input(&mut s, 0);
    let group = input(&mut s, 1);
    let (stride, start, four, sixteen) = (
        s.m.i32(group_stride),
        s.m.i32(index_offset),
        s.m.i32(4),
        s.m.i32(16),
    );
    let base = s.m.bin(b, Bin::Mul, group, stride);
    let index_at = s.m.bin(b, Bin::Mul, vertex, four);
    let index_start = s.m.bin(b, Bin::Add, base, start);
    let index_at = s.m.bin(b, Bin::Add, index_start, index_at);
    let h = s.root_srv_handle(MESH_FALLBACK_OUTPUT_SLOT);
    let none = s.m.undef(s.t.i32);
    let one = s.m.i8(1);
    let index = s.op(
        b,
        "rawBufferLoad.f32",
        Attr::ReadOnly,
        s.t.res_ret,
        139,
        &[h, index_at, none, one, four],
    );
    let index = s.m.extract(b, index, 0);
    let index = s.m.cast(b, Cast::Bitcast, index, s.t.i32);
    let limit = s.m.i32(index_offset / 16);
    let zero = s.m.i32(0);
    let valid = s.m.cmp(b, pred::IULT, index, limit);
    let index = s.m.select(b, valid, index, zero);
    let vertex_at = s.m.bin(b, Bin::Mul, index, sixteen);
    let vertex_at = s.m.bin(b, Bin::Add, base, vertex_at);
    let all = s.m.i8(15);
    let position = s.op(
        b,
        "rawBufferLoad.f32",
        Attr::ReadOnly,
        s.t.res_ret,
        139,
        &[h, vertex_at, none, all, four],
    );
    for column in 0..4 {
        let val = s.m.extract(b, position, column);
        let args = [s.m.i32(0), s.m.i32(0), s.m.i8(column as u8), val];
        s.op(b, "storeOutput.f32", Attr::NoUnwind, s.t.void, 5, &args);
    }
    s.m.terminate(b, Term::Ret);
    Ok(s.finish())
}
