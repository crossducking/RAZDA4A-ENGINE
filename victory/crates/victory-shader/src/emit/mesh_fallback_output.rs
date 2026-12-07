//! Position-only mesh output in group memory and in the raster input buffer.

use super::*;

impl Lower<'_> {
    pub(super) fn mesh_fallback_lds(&mut self, index: V) -> V {
        let lds = self.s.lds();
        self.s.m.element(self.cur, lds, index)
    }

    pub(super) fn mesh_fallback_primitive_slot(&mut self, lane: V) -> V {
        let threads = self.s.m.i32(self.s.threads.expect("guest mesh stage")[0]);
        let index = self.s.m.bin(self.cur, Bin::Add, lane, threads);
        self.mesh_fallback_lds(index)
    }

    fn mesh_fallback_count_slots(&mut self) -> [V; 2] {
        let base = 2 * self.s.threads.expect("guest mesh stage")[0];
        [base, base + 1].map(|index| {
            let index = self.s.m.i32(index);
            self.mesh_fallback_lds(index)
        })
    }

    fn mesh_fallback_position_slots(&mut self, lane: V) -> [V; 4] {
        let c = self.cur;
        let first = self.s.m.i32(2 * self.s.threads.expect("guest mesh stage")[0] + 2);
        let stride = self.s.m.i32(4);
        let start = self.s.m.bin(c, Bin::Mul, lane, stride);
        let start = self.s.m.bin(c, Bin::Add, start, first);
        std::array::from_fn(|column| {
            let column = self.s.m.i32(column as u32);
            let index = self.s.m.bin(c, Bin::Add, start, column);
            self.mesh_fallback_lds(index)
        })
    }

    pub(super) fn mesh_fallback_position_export(&mut self, lane: V, export: &Export) -> Result<(), Why> {
        let slots = self.mesh_fallback_position_slots(lane);
        for (slot, value) in slots.into_iter().zip(export.values) {
            if let Some(value) = value {
                let value = self.i32_of(value)?;
                self.s.m.store(self.cur, slot, value);
            }
        }
        // A lane owns its position and mask; other lanes only read the
        // completed mask after the final group barrier.
        let flag = self.mesh_fallback_lds(lane);
        let previous = self.s.m.load(self.cur, flag);
        let written = self.s.m.i32(mesh_position_mask(export));
        let valid = self.s.m.bin(self.cur, Bin::Or, previous, written);
        self.s.m.store(self.cur, flag, valid);
        Ok(())
    }

    pub(super) fn mesh_fallback_guard(&mut self, bound: V, guard: Option<V>) -> V {
        guard.map_or(bound, |g| self.s.m.bin(self.cur, Bin::And, bound, g))
    }

    fn mesh_fallback_barrier(&mut self) {
        // Always converge the whole group and fence the fallback's own LDS.
        let mode = self.s.m.i32(1 | 8);
        self.s.op(self.cur, "barrier", Attr::NoDuplicate, self.s.t.void, 80, &[mode]);
    }

    pub(super) fn mesh_fallback_initialize(&mut self, allocation: bool) {
        let lane = self.mesh_thread();
        let vertex = self.mesh_fallback_lds(lane);
        let primitive = self.mesh_fallback_primitive_slot(lane);
        let zero = self.s.m.i32(0);
        let culled = self.s.m.i32(1 << 31);
        self.s.m.store(self.cur, vertex, zero);
        self.s.m.store(self.cur, primitive, culled);
        if allocation {
            let first = self.s.m.cmp(self.cur, pred::EQ, lane, zero);
            let at = self.begin_guarded(Some(first));
            let [least, most] = self.mesh_fallback_count_slots();
            let absent = self.s.m.i32(u32::MAX);
            self.s.m.store(self.cur, least, absent);
            self.s.m.store(self.cur, most, zero);
            self.end_guarded(at, &[]);
            self.mesh_fallback_barrier();
        }
    }

    pub(super) fn mesh_fallback_allocate(&mut self, inst: &Inst, (block, i): Site) -> Result<(), Why> {
        let m0 = inst.read(Reg::S(crate::ir::M0)).ok_or("a mesh allocation without M0")?;
        let request = self.i32_of(m0)?;
        let guard = self.guard(block, i)?;
        let at = self.begin_guarded(guard);
        let [least, most] = self.mesh_fallback_count_slots();
        // The mesh stage normally sends once. Identical requests may reach
        // more lanes in DXIL. Retain the extrema so a conflicting request
        // cannot silently publish geometry under an arbitrary count.
        self.s.m.atomic(self.cur, Rmw::UMin, least, request);
        self.s.m.atomic(self.cur, Rmw::UMax, most, request);
        self.end_guarded(at, &[]);
        Ok(())
    }

    fn mesh_fallback_counts(&mut self, allocation: bool) -> [V; 2] {
        let mesh = self.s.mesh.expect("guest mesh stage");
        let vertices = self.s.m.i32(mesh.max_vertices);
        let primitives = self.s.m.i32(mesh.max_primitives);
        if !allocation {
            return [vertices, primitives];
        }
        let [least, most] = self.mesh_fallback_count_slots();
        let c = self.cur;
        let (least, most) = (self.s.m.load(c, least), self.s.m.load(c, most));
        let same = self.s.m.cmp(c, pred::EQ, least, most);
        let mask = self.s.m.i32(0xFFF);
        let shift = self.s.m.i32(12);
        let v = self.s.m.bin(c, Bin::And, least, mask);
        let p = self.s.m.bin(c, Bin::LShr, least, shift);
        let v_ok = self.s.m.cmp(c, pred::IULE, v, vertices);
        let p_ok = self.s.m.cmp(c, pred::IULE, p, primitives);
        let fit = self.s.m.bin(c, Bin::And, v_ok, p_ok);
        let valid = self.s.m.bin(c, Bin::And, same, fit);
        let zero = self.s.m.i32(0);
        [v, p].map(|count| self.s.m.select(c, valid, count, zero))
    }

    pub(super) fn mesh_fallback_finish(&mut self, allocation: bool, partial_positions: bool) {
        self.cur = self.mesh_fallback_end.expect("tracked mesh stage");
        self.mesh_fallback_barrier();
        let [vertex_count, primitive_count] = self.mesh_fallback_counts(allocation);
        let mesh = self.s.mesh.expect("guest mesh stage");
        let lane = self.mesh_thread();
        let zero = self.s.m.i32(0);
        let complete = self.s.m.i32(MESH_POSITION_COMPLETE);
        let vertex = self.mesh_fallback_lds(lane);
        let mask = self.s.m.load(self.cur, vertex);
        let max_vertices = self.s.m.i32(mesh.max_vertices);
        let inside = self.s.m.cmp(self.cur, pred::IULT, lane, max_vertices);
        let one = self.s.m.i32(1.0_f32.to_bits());
        let placeholder = [zero, zero, zero, one];
        if partial_positions {
            let inside = self.begin_guarded(Some(inside));
            let valid = self.s.m.cmp(self.cur, pred::EQ, mask, complete);
            let read = self.begin_guarded(Some(valid));
            // Load only initialized channels. Incomplete vertices get a
            // placeholder and all primitives referencing them are culled.
            let position = self.mesh_fallback_position_slots(lane)
                .map(|slot| self.s.m.load(self.cur, slot));
            let pairs = std::array::from_fn::<_, 4, _>(|i| (position[i], placeholder[i]));
            let values = self.end_guarded(read, &pairs);
            self.store_mesh_fallback(lane, false, &values);
            self.end_guarded(inside, &[]);
        } else {
            let empty = self.s.m.cmp(self.cur, pred::NE, mask, complete);
            let write_position = self.s.m.bin(self.cur, Bin::And, empty, inside);
            let at = self.begin_guarded(Some(write_position));
            self.store_mesh_fallback(lane, false, &placeholder);
            self.end_guarded(at, &[]);
        }

        let max_primitives = self.s.m.i32(mesh.max_primitives);
        let inside = self.s.m.cmp(self.cur, pred::IULT, lane, max_primitives);
        let at = self.begin_guarded(Some(inside));
        let slot = self.mesh_fallback_primitive_slot(lane);
        let packed = self.s.m.load(self.cur, slot);
        let (indices, culled) = self.mesh_indices(packed, Some(vertex_count));
        let c = self.cur;
        let trailing = self.s.m.cmp(c, pred::IUGE, lane, primitive_count);
        let mut culled = self.s.m.bin(c, Bin::Or, culled, trailing);
        for index in indices {
            // The shared-memory lookup is bounded even for a malformed
            // corner index. Those primitives were already marked culled.
            let in_range = self.s.m.cmp(c, pred::IULT, index, vertex_count);
            let safe_index = self.s.m.select(c, in_range, index, zero);
            let vertex = self.mesh_fallback_lds(safe_index);
            let valid = self.s.m.load(c, vertex);
            let missing = self.s.m.cmp(c, pred::NE, valid, complete);
            culled = self.s.m.bin(c, Bin::Or, culled, missing);
        }
        let indices = indices.map(|i| self.s.m.select(c, culled, zero, i));
        self.store_mesh_fallback(lane, true, &indices);
        self.end_guarded(at, &[]);
        self.s.m.terminate(self.cur, Term::Ret);
    }

    pub(super) fn store_mesh_fallback(&mut self, lane: V, primitive: bool, values: &[V]) {
        use super::super::MeshFallback;
        let h = self.s.root_uav_handle(super::super::MESH_FALLBACK_OUTPUT_SLOT);
        let Val::I32(group) = self.compute_id("groupId.i32", 94, 0) else {
            unreachable!()
        };
        let mesh = self.s.mesh.expect("guest mesh stage");
        let vertex_bytes = mesh.max_vertices * MeshFallback::POSITION_BYTES;
        let group_bytes = vertex_bytes + mesh.max_primitives * MeshFallback::PRIMITIVE_BYTES;
        let c = self.cur;
        let group_bytes = self.s.m.i32(group_bytes);
        let group_start = self.s.m.bin(c, Bin::Mul, group, group_bytes);
        let stride = if primitive {
            MeshFallback::PRIMITIVE_BYTES
        } else {
            MeshFallback::POSITION_BYTES
        };
        let stride = self.s.m.i32(stride);
        let offset = self.s.m.bin(c, Bin::Mul, lane, stride);
        let mut byte = self.s.m.bin(c, Bin::Add, group_start, offset);
        if primitive {
            let base = self.s.m.i32(vertex_bytes);
            byte = self.s.m.bin(c, Bin::Add, byte, base);
        }
        let undef = self.s.m.undef(self.s.t.i32);
        let mut args = [h, byte, undef, undef, undef, undef, undef, undef, undef];
        args[3..3 + values.len()].copy_from_slice(values);
        args[7] = self.s.m.i8((1 << values.len()) - 1);
        args[8] = self.s.m.i32(4);
        self.s.op(c, "rawBufferStore.i32", Attr::NoUnwind, self.s.t.void, 140, &args);
    }
}
