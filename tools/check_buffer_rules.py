"""Run isolated pure Rust buffer rules from the frozen control on the local host."""
from pathlib import Path
import shutil
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
# Line numbers refer exclusively to this immutable revision. No D3D or Win32 calls.
CONTROL = "c6540665c5557073e7817f56889316eaaa0e8c48"
PARTS = {
    "host.rs": [(3710, 3712), (3736, 3751)],  # ready prefix of completed graphics work
    "host/upq.rs": [(45, 71), (300, 308)],  # size and choice of reusable slots
    "host/send.rs": [(31, 36), (223, 226), (237, 278), (512, 567)],  # upload layout
    "shadow.rs": [(6193, 6193), (6216, 6228), (6295, 6305), (6792, 6805), (6842, 6870)],
}

CASES = """
#[test]
fn reuse_keeps_large_capacity_and_prefers_the_smallest_fit() {
    let mib = 1u64 << 20;
    let slots = [64 * mib, 4 * mib, 16 * mib];
    assert_eq!(idle_slot(5 * mib, slots.into_iter()), Some(2));
    assert_eq!(idle_slot(65 * mib, slots.into_iter()), Some(0));
    assert_eq!(idle_slot(mib, [].into_iter()), None);
    assert_eq!(bounce_size(Some(64 * mib), 65 * mib), Some(128 * mib));
    assert_eq!(bounce_size(Some(128 * mib), mib), None);
}

#[test]
fn equal_volume_does_not_identify_the_bytes_or_the_version() {
    // Each update touches 48 of 64 pieces and entirely different subsets of bytes
    // within their 32 common pieces. Both reports would show the same traffic.
    let kib = 1024usize;
    let a: Vec<_> = (0..48).map(|i| (i*64*kib, i*64*kib + 32*kib)).collect();
    let b: Vec<_> = (16..64).map(|i| (i*64*kib + 32*kib, (i+1)*64*kib)).collect();
    for spans in [&a, &b] {
        let mut used = 0;
        let copy = plan_copy(0, true, spans, &mut used, &mut Vec::new());
        assert_eq!(copy.runs.len(), 48);
        assert_eq!(used, 48 * 32 * 1024);
        assert_eq!(copy.pairs.1, 0);
    }
    assert!(a.iter().all(|&(x, y)| b.iter().all(|&(u, v)| y <= u || v <= x)));
}
"""


def main():
    parts = []
    for path, chunks in PARTS.items():
        src = subprocess.check_output(
            ["git", "--no-replace-objects", "show", f"{CONTROL}:victory/crates/victory-gpu/src/{path}"],
            cwd=ROOT, text=True).splitlines()
        for first, last in chunks:
            parts.extend(src[first - 1:last])
    rustc = "rustc"
    if shutil.which("rustup"):
        rustc = subprocess.check_output(["rustup", "which", "--toolchain", "1.98.1", "rustc"],
                                        text=True).strip()
    with tempfile.TemporaryDirectory(prefix="buffer-rules-") as tmp:
        binary = Path(tmp) / "rules"
        subprocess.run([rustc, "--test", "--edition=2024", "--crate-name", "buffer_rules",
                        "-", "-o", str(binary)], input="\n".join(parts) + CASES,
                       cwd=tmp, text=True, check=True)
        subprocess.run([str(binary)], cwd=tmp, check=True)


if __name__ == "__main__":
    main()
