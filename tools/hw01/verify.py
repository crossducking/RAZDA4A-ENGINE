"""Generate disposable blocks or independently validate the raw timings."""
import csv
import math
import random
import sys
import zlib
from collections import defaultdict
from pathlib import Path

MIB = 1 << 20


def fixture():
    rng = random.Random(42)
    for size in (4 * MIB, 16 * MIB):
        raw = b"".join(rng.randbytes(8192) * 2 for _ in range(size // 16384))
        with Path(f"{size}.z").open("xb") as out:
            out.write(zlib.compress(raw, 1))


def check(mode):
    sizes = [65536, 262144, MIB, 4 * MIB, 16 * MIB]
    device = Path("device.txt").read_text(encoding="utf-16")
    raw = defaultdict(list)
    with Path("samples.csv").open() as src:
        for name, size, index, value in list(csv.reader(src))[1:]:
            vals = raw[name, int(size)]
            assert len(vals) == int(index)
            assert math.isfinite(float(value)) and float(value) >= 0
            vals.append(float(value))
    seen = set()
    with Path("stats.csv").open() as src:
        for name, size, n, p50, p95 in list(csv.reader(src))[1:]:
            key = name, int(size)
            assert key not in seen
            seen.add(key)
            v = sorted(raw[key])
            assert len(v) == int(n) >= 31
            assert v[(len(v) - 1) // 2] == float(p50)
            assert v[math.ceil(len(v) * .95) - 1] == float(p95)
    assert seen == set(raw)
    if mode in ("local", "bridge", "regions"):
        required = set()
        if mode == "regions":
            assert "regions exact, sizes=5" in device
            required = {(f"{q}_{shape}_{phase}", n*MIB) for q in ("copy", "direct")
                        for shape in ("one", "split") for phase in ("e2e", "record", "submit")
                        for n in (1, 4, 16, 32, 64)}
        elif mode == "local":
            timed = "COPY timestamps=1" in device
            assert f"local exact, queues={3 if timed else 2}, region sizes=6" in device
            columns = ["copy_plain_wall", "direct_wall", "direct_gpu"]
            if timed:
                columns += ["copy_marked_wall", "copy_marked_gpu"]
            regions = [n * MIB for n in (4, 16, 32, 64, 128, 256)]
            for column in columns:
                required.update(("single_" + column, n) for n in [4096, 65536, MIB] + regions)
                required.update(("stream_" + column, n) for n in regions)
        else:
            assert "bridge exact, sizes=6" in device
            for col in ("ram_vram", "vram_ram", "readback_ram",
                        "roundtrip_cpu_wait", "roundtrip_queue_wait"):
                required.update((col, n) for n in (4096, 65536, MIB, 4*MIB, 16*MIB, 64*MIB))
        assert seen == required
        assert all(len(v) == (42 if mode == "regions" else 41) and min(v) > 0 for v in raw.values())
        print(f"{len(seen)} series, {sum(map(len, raw.values()))} samples verified")
        return
    for size in sizes:
        assert f"BC7 {size} bytes: all 3 routes exact" in device
        for route in ("cpu", "direct", "staged"):
            assert len(raw[route + "_e2e", size]) == 41
            if mode == "full" and size >= 4 * MIB:
                assert len(raw[route + "_zlib_e2e", size]) == 31
    if mode == "full":
        for key in [("gpu_load_ram", 64 * MIB), ("64_waits", 4 * MIB),
                    ("pcie_draw_paired_wall", 16 * MIB), ("foreground_bg10", 4 * MIB),
                    ("read_C", 4096), ("read_D", 4096), ("meta_write", 2395648)]:
            assert key in seen
    print(f"{len(seen)} series, {sum(map(len, raw.values()))} samples verified")


if __name__ == "__main__":
    if sys.argv[1] == "fixture":
        fixture()
    elif sys.argv[1] in ("full", "quick", "local", "bridge", "regions"):
        check(sys.argv[1])
    else:
        raise ValueError("expected fixture, quick, full, local, bridge or regions")
