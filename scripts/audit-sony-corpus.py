"""Census an ILCE-7RM6 export and DAT files or folders without retaining setting values.

The first file supplies the shape of all 41 sections. Identical payloads are
counted once for variation, even when an export has a different header date.
"""

import argparse
from collections import Counter, defaultdict
from hashlib import sha256
import json
from pathlib import Path
import struct


def offsets(data, start, end):
    layout = []
    while start < end:
        length, = struct.unpack_from("<I", data, start)
        start += 4
        rows = {}
        for _ in range(length):
            key, marker, width, count = struct.unpack_from("<4H", data, start)
            if marker != 0x02cf or key in rows:
                raise ValueError("unexpected record header")
            start += 8
            rows[key] = (width, count, start)
            start += width * count
        layout.append(rows)
    if start != end:
        raise ValueError("section boundary mismatch")
    return layout


def matching_layout(actual, expected):
    return len(actual) == len(expected) and all(
        list(rows.items()) == list(golden.items()) for rows, golden in zip(actual, expected)
    )


def tally(values, data, layout):
    for section in layout:
        for key, (width, count, start) in section.items():
            values[key].add(data[start:start + width * count])


def census(base, inputs):
    data = base.read_bytes()
    if not data.startswith(b"SONY1ILCE-7RM6\0"):
        raise ValueError("expected an ILCE-7RM6 baseline")
    layout = offsets(data, 60, len(data) - 4)
    if len(layout) != 41:
        raise ValueError("expected global section and 40 memory sections")
    mem_start = next(iter(layout[1].values()))[2] - 12
    paths = {base.resolve()}
    for path in inputs:
        paths.update(p.resolve() for p in (path.rglob("*") if path.is_dir() else [path])
                     if p.is_file() and p.suffix.lower() == ".dat")
    g_values, m_values = defaultdict(set), defaultdict(set)
    globals_seen, memories_seen, files, bodies = set(), set(), set(), set()
    counts = Counter()
    for path in sorted(paths):
        data = path.read_bytes()
        if not data.startswith(b"SONY1ILCE-7RM6\0"):
            counts["other_format_or_model"] += 1
            continue
        valid = (len(data) >= 64 and sum(b << (i % 8) for i, b in enumerate(data[:57])) % 256 == data[57]
                 and sum(data[60:-4]) % (1 << 32) == int.from_bytes(data[-4:], "little"))
        if not valid:
            counts["invalid_checksum"] += 1
            continue
        full = sha256(data).digest()
        if full in files:
            counts["matching_layout_files"] += 1
            continue
        g = sha256(data[60:mem_start]).digest()
        m = sha256(data[mem_start:-4]).digest()
        new_g, new_m = g not in globals_seen, m not in memories_seen
        try:
            if ((new_g and not matching_layout(offsets(data, 60, mem_start), layout[:1])) or
                    (new_m and not matching_layout(offsets(data, mem_start, len(data) - 4), layout[1:]))):
                raise ValueError("different layout")
        except (ValueError, struct.error):
            counts["different_layout"] += 1
            continue
        files.add(full)
        bodies.add((g, m))
        if new_g:
            globals_seen.add(g)
            tally(g_values, data, layout[:1])
        if new_m:
            memories_seen.add(m)
            tally(m_values, data, layout[1:])
        counts["matching_layout_files"] += 1
    return dict(files_scanned=len(paths), **counts, distinct_files=len(files), distinct_bodies=len(bodies),
                distinct_global_sections=len(globals_seen), distinct_sets_of_40_memories=len(memories_seen),
                global_value_counts={f"0x{k:04X}": len(v) for k, v in g_values.items()},
                memory_value_counts={f"0x{k:04X}": len(v) for k, v in m_values.items()})


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("baseline", type=Path)
    parser.add_argument("inputs", nargs="+", type=Path)
    parser.add_argument("--output", required=True, type=Path)
    args = parser.parse_args()
    result = census(args.baseline, args.inputs)
    args.output.write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")
    print(json.dumps({k: v for k, v in result.items() if not isinstance(v, dict)}))
