"""Reproduce the cross-model reference ranges from two public SONY1 exports.

Run with the α1 II fw4 Camset sample followed by Alex Mustard's α7R VI export.
Print α7R VI start, end and corresponding α1 II start, in record-ID order.
"""

import argparse
import hashlib
import json
import struct
from collections import Counter, defaultdict
from pathlib import Path


def read_sections(path, digest):
    data = path.read_bytes()
    if hashlib.sha256(data).hexdigest() != digest:
        raise ValueError(f"Unexpected sample SHA-256 for {path}")
    sections = []
    offset = 60
    while offset < len(data) - 4:
        records = {}
        length, = struct.unpack_from("<I", data, offset)
        offset += 4
        for _ in range(length):
            key, marker, width, count = struct.unpack_from("<4H", data, offset)
            offset += 8
            if marker != 0x02CF or key in records:
                raise ValueError("Unexpected record header in reference sample")
            end = offset + width * count
            records[key] = (width, count, data[offset:end])
            offset = end
        sections.append(records)
    if offset != len(data) - 4:
        raise ValueError("Unexpected end of sample")
    return sections


def inventory(sections):
    def shapes(rows):
        return {key: field[:2] for key, field in rows.items()}

    global_fields, memory = map(shapes, sections[:2])
    if any(shapes(rows) != memory for rows in sections[2:]):
        raise ValueError("Memory sections have different record shapes")
    return [(key, (global_fields.get(key), memory.get(key)))
            for key in sorted(global_fields.keys() | memory.keys())]


def unique_windows(rows, width):
    windows = defaultdict(list)
    for i, (first, _) in enumerate(rows[:len(rows) - width + 1]):
        signature = tuple((key - first, shape) for key, shape in rows[i:i + width])
        windows[signature].append(i)
    return {key: hits[0] for key, hits in windows.items() if len(hits) == 1}


def matching_runs(before, after, width=19):
    old_windows = unique_windows(before, width)
    runs = set()
    for signature, j in unique_windows(after, width).items():
        if signature not in old_windows:
            continue
        i = old_windows[signature]
        delta = after[j][0] - before[i][0]
        if any(lo <= j <= hi and shift == delta for lo, hi, shift in runs):
            continue

        def matches(a, b):
            return after[b][0] - before[a][0] == delta and before[a][1] == after[b][1]

        left, right = j, j + width - 1
        while left and i + left - j > 0 and matches(i + left - j - 1, left - 1):
            left -= 1
        while right + 1 < len(after) and i + right - j + 1 < len(before) and matches(i + right - j + 1, right + 1):
            right += 1
        runs.add((left, right, delta))
    return sorted((after[lo][0], after[hi][0], shift) for lo, hi, shift in runs)


def corroborating_values(old, new, low, high, shift):
    # Shared defaults such as zero and one convey little about a field's identity.
    witnesses = set()
    for before, after in zip(old[:2], new[:2]):
        old_counts, new_counts = [Counter(raw for _, _, raw in rows.values())
                                  for rows in (before, after)]
        for key, field in after.items():
            raw = field[2]
            if (low <= key <= high and before.get(key - shift) == field
                    and set(raw) - {0, 1, 255} and max(old_counts[raw], new_counts[raw]) <= 12):
                witnesses.add(raw)
    return witnesses


def memory_signatures(sections):
    mapping_dir = Path(__file__).resolve().parents[1] / "crates/core/src/profiles/mapping"
    load = lambda name: json.loads((mapping_dir / name).read_text(encoding="utf-8"))
    groups = load("ilce-7rm6-1.00.json")["usb_groups"] + load("ilce-7rm6-a-mode.json")
    result = {}
    for group in groups:
        ids = group["ids"]
        shapes = group.get("shapes", {})
        found = {b"".join(rows[k][2] for k in ids).hex().upper() for rows in sections[1:]
                 if all(k in rows and rows[k][:2] == tuple(shapes.get(str(k), (1, 1))) for k in ids)}
        witnessed = sorted(found.intersection(group["values"]))
        if len(witnessed) >= 2:
            result[group["name"]] = witnessed
    return result


def verify_additional_families(old, new):
    """Recheck short, independently anchored runs and the ordinals between them."""
    old_layout, new_layout = inventory(old), inventory(new)

    def span(layout, lo, hi):
        return [(i, shape) for i, shape in layout if lo <= i <= hi]

    def aligned_run(lo, hi, start):
        actual = span(new_layout, lo, hi)
        expected = span(old_layout, start, start + hi - lo)
        if [(i - lo, s) for i, s in actual] != [(i - start, s) for i, s in expected]:
            raise ValueError(f"Joint global/MR shape changed at {lo:#06x}")

    # Three adjacent USB-measured stabilization controls, three measured
    # interval controls, and the named movie MR frame rates bound these.
    ranges = [(0x030b, 0x0316, 0x02f4), (0x0c45, 0x0c59, 0x0c2d),
              (0x13ee, 0x142e, 0x1315), (0x1454, 0x146a, 0x1393),
              (0x18bc, 0x18c8, 0x1903)]
    for run in ranges + [(0x1430, 0x1452, 0x1363), (0x16c0, 0x16ef, 0x16c4),
                         (0x170f, 0x1732, 0x170f), (0x1874, 0x188c, 0x18b7),
                         (0x1897, 0x18ba, 0x18dc), (0x18b6, 0x18cd, 0x18fd),
                         (0x1480, 0x148b, 0x13ee), (0x148d, 0x14a3, 0x13fd),
                         (0x153d, 0x1544, 0x1472)]:
        aligned_run(*run)

    # The twelve Drive Mode Limit ticks follow the run that starts at the custom white
    # balance size, which USB changes located at 0x1480. They are 0 or 1 in every section
    # of both bodies. Nothing lies between the aspect marker records and the verified run
    # after them, and both of their level slots hold the same uncommon default.
    ticks = range(0x148d, 0x14a4, 2)
    if any(rows[key - shift][2] not in (bytes(1), bytes([1]))
           for body, shift in ((new, 0), (old, 0x90)) for rows in body for key in ticks
           if key - shift in rows):
        raise ValueError("Unexpected value among the Drive Mode Limit ticks")
    if span(new_layout, 0x14a4, 0x153b) or span(old_layout, 0x147a, 0x147b):
        raise ValueError("Unexpected records beside the aspect markers")
    if any(body[0][key][2] != bytes([12])
           for body, keys in ((new, (0x1541, 0x1544)), (old, (0x1476, 0x1479))) for key in keys):
        raise ValueError("Missing the aspect marker level witnesses")

    # These bounded spans contain the same number of records, in exactly
    # the same joint global/MR shape order, even where the numeric gaps differ.
    for new_lo, new_hi, old_lo, old_hi, pairs in [
        (0x77, 0x10c, 0x77, 0x112, [(0x7d, 0x78), (0xc7, 0xcb)]),
        (0x0fd6, 0x1034, 0x0f9c, 0x0fdb, [(0x1010, 0x0fbb)]),
        (0x1277, 0x1387, 0x1199, 0x12ab,
         [(i, i - (0xee if i < 0x1376 else 0xe8)) for i in range(0x1370, 0x1387)]),
        (0x13c4, 0x13d7, 0x12e8, 0x12fe, [(0x13cf, 0x12f5), (0x13d3, 0x12f9)]),
        (0x1602, 0x167a, 0x1539, 0x167b, [(0x1678, 0x1672)]),
        (0x16ae, 0x16bf, 0x16af, 0x16c3,
         [(0x16b2, 0x16b2)] + [(i, i+3) for i in range(0x16ba, 0x16c0)]),
        (0x1733, 0x1873, 0x1733, 0x18b6, [(0x186b, 0x18a6)]),
    ]:
        a, b = span(new_layout, new_lo, new_hi), span(old_layout, old_lo, old_hi)
        if [s for _, s in a] != [s for _, s in b]:
            raise ValueError(f"Unequal bounded shapes at {new_lo:#06x}")
        matched = dict((i, j) for (i, _), (j, _) in zip(a, b))
        if any(matched.get(i) != j for i, j in pairs):
            raise ValueError(f"Ordinal mismatch at {new_lo:#06x}")

    # Unlike the two axes' frequent center defaults, the three independent
    # Y values in the published 40 memories distinguish a repeated coordinate.
    words = [int.from_bytes(r[0x1462][2], "little") for r in new[1:]]
    if set(words) != {240, 297, 373} or any(
        r[k] != r[0x1462] for r in new[1:] for k in (0x1412, 0x1414, 0x1416)
    ):
        raise ValueError("Missing the Custom 1 coordinate witnesses")
    for body, start in [(old, 0x1363), (new, 0x1430)]:
        for j in range(18):
            key = start + 2*j
            expected = 320 if j % 6 < 3 else 240
            if key in body[0] or any(int.from_bytes(m[key][2], "little") != expected for m in body[1:]):
                raise ValueError("Unexpected scope or axis for registered-area coordinates")
    return ranges


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("alpha1ii", type=Path)
    parser.add_argument("alpha7rvi", type=Path)
    parser.add_argument("--memory-signatures", type=Path,
                        help="write distinct complete tuples matching measured global values")
    args = parser.parse_args()
    old = read_sections(args.alpha1ii, "d9060b31b44d56e28464c3ffd9694d7a2127f2016a24e490a34eb5a4b2b8f64b")
    new = read_sections(args.alpha7rvi, "05ce9ad7d393af0437aa0181b1672d423269410b041f9c84211cff0dcdc2aa03")
    if args.memory_signatures:
        args.memory_signatures.write_text(json.dumps(memory_signatures(new), indent=2) + "\n", encoding="utf-8")
    ranges = [(lo, hi, lo - shift) for lo, hi, shift in matching_runs(inventory(old), inventory(new))
              if len(corroborating_values(old, new, lo, hi, shift)) >= 2]
    # These smaller runs have additional semantic witnesses. On the α7R VI,
    # independent USB changes locate monitor brightness and grid display in the
    # first, and ISO and focus-area linked records in the second. The third
    # contains two distinct rare payloads and a tested movie-format flag.
    for width, lo, hi, shift, anchors in [
        (9, 0x0018, 0x0076, 0, (0x0052, 0x0068)),
        (19, 0x1035, 0x1063, 0x59, (0x1037, 0x1043)),
        (13, 0x167b, 0x16ad, -1, (0x16ad,)),
    ]:
        if (lo, hi, shift) not in matching_runs(inventory(old), inventory(new), width):
            raise ValueError("anchored run lost its unique bidirectional alignment")
        if any(new[0][k][:2] != old[0][k - shift][:2] for k in anchors):
            raise ValueError("anchor shape mismatch")
        if lo == 0x167b and len(corroborating_values(old, new, lo, hi, shift)) < 2:
            raise ValueError("missing independent payload witnesses")
        ranges.append((lo, hi, lo - shift))
    for candidate in [(0x127c, 0x130c, 0xdd), (0x13d8, 0x142e, 0xd9)]:
        if candidate not in matching_runs(inventory(old), inventory(new), 19):
            raise ValueError("unverified candidate lost its unique 19-record neighborhood")
    # XS and XL vary independently across the owner's four menu readouts.
    # The ten contiguous Focus Area Limit flags share this alignment; the
    # later custom-area runs have separate coordinate evidence.
    flags = range(0x13d8, 0x13eb, 2)
    if any(rows[section][key - delta][:2] != (1, 1) for rows, delta in ((new, 0), (old, 0xd9))
           for section in range(len(rows)) for key in flags):
        raise ValueError("unexpected shape in the anchored focus-area flags")
    ranges.append((0x13d8, 0x13ea, 0x12ff))
    ranges.extend(verify_additional_families(old, new))
    ranges.sort()
    if any(hi >= next_lo or start + hi - lo >= next_start
           for (lo, hi, start), (next_lo, _, next_start) in zip(ranges, ranges[1:])):
        raise ValueError("Overlapping reference alignments")
    for lo, hi, start in ranges:
        print(f"    (0x{lo:04x}, 0x{hi:04x}, 0x{start:04x}),")


if __name__ == "__main__":
    main()
