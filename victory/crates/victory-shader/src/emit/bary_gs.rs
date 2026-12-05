//! Shared signature contract for the flat copies of triangle inputs.

use super::container::SigElement;
use crate::ShaderError;

const CORNER_PREFIXES: [&str; 3] = [
    "VICTORYCORNER0_",
    "VICTORYCORNER1_",
    "VICTORYCORNER2_",
];
pub(super) const SIGNATURE_ROWS: u32 = 32;
// Barycentric weights use rows 30 and 31, including weights lowered later.
const FIRST_WEIGHT_ROW: u32 = 30;

pub(super) fn corner_source(name: &str) -> Option<(usize, &str)> {
    CORNER_PREFIXES
        .iter()
        .enumerate()
        .find_map(|(corner, prefix)| name.strip_prefix(prefix).map(|source| (corner, source)))
}

/// Find or append a flat PS input for one corner of a source element.
pub(super) fn corner_input(
    inputs: &mut Vec<SigElement>,
    source: usize,
    corner: u8,
) -> Result<usize, &'static str> {
    let e = &inputs[source];
    if e.kind != 0 || e.row.is_none() || corner_source(&e.name).is_some()
        || !matches!(e.comp, 4 | 5 | 9)
    {
        return Err("unsupported per-vertex input for triangle geometry shader");
    }
    if inputs.iter().enumerate().any(|(id, other)| {
        id != source && other.kind == 0 && other.index == e.index
            && other.name.eq_ignore_ascii_case(&e.name)
    }) {
        return Err("ambiguous per-vertex input semantic");
    }
    let name = format!("{}{}", CORNER_PREFIXES[usize::from(corner)], e.name);
    if let Some(id) = inputs.iter().position(|other| {
        other.index == e.index && other.name.eq_ignore_ascii_case(&name)
    }) {
        if id > source && inputs[id].name == name && inputs[id].kind == 0
            && inputs[id].comp == e.comp && inputs[id].interp == 1
            && inputs[id].col == 0 && inputs[id].cols == e.cols && !inputs[id].half
        {
            return Ok(id);
        }
        return Err("a triangle corner input semantic collision");
    }
    let row = (0..FIRST_WEIGHT_ROW)
        .rev()
        .find(|&row| !inputs.iter().any(|other| other.row == Some(row)))
        .ok_or("no free pixel input register for a triangle corner")?;
    let index = e.index;
    let comp = e.comp;
    let cols = e.cols;
    inputs.push(SigElement {
        name,
        index,
        kind: 0,
        comp,
        interp: 1,
        row: Some(row),
        col: 0,
        cols,
        usage: 0,
        half: false,
    });
    Ok(inputs.len() - 1)
}

/// Resolve the semantic to an input element ID. DXIL loadInput columns are
/// relative to that element even when the signature packs it at a nonzero col.
pub(super) fn match_source(
    inputs: &[SigElement],
    wanted: &SigElement,
    source: &str,
) -> Result<usize, ShaderError> {
    let mut matches = inputs.iter().enumerate().filter(|(_, e)| {
        e.kind == 0 && e.index == wanted.index && e.name.eq_ignore_ascii_case(source)
    });
    let error = |what| ShaderError::Unsupported { offset: 0, what };
    let (id, e) = matches.next().ok_or_else(|| error("missing VS output for a triangle corner"))?;
    if matches.next().is_some() || wanted.kind != 0 || wanted.col != 0 || wanted.half
        || e.comp != wanted.comp || e.cols < wanted.cols || e.half
    {
        return Err(error("incompatible VS output for a triangle corner"));
    }
    Ok(id)
}
