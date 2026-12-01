"""Reproduce the cross-model reference ranges from two public SONY1 exports.

Run with the α1 II fw4 Camset sample followed by Alex Mustard's α7R VI export.
Print α7R VI start, end and corresponding α1 II start, in record-ID order.
"""

import argparse
import hashlib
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


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("alpha1ii", type=Path)
    parser.add_argument("alpha7rvi", type=Path)
    args = parser.parse_args()
    old = read_sections(args.alpha1ii, "d9060b31b44d56e28464c3ffd9694d7a2127f2016a24e490a34eb5a4b2b8f64b")
    new = read_sections(args.alpha7rvi, "05ce9ad7d393af0437aa0181b1672d423269410b041f9c84211cff0dcdc2aa03")
    ranges = [(lo, hi, lo - shift) for lo, hi, shift in matching_runs(inventory(old), inventory(new))
              if len(corroborating_values(old, new, lo, hi, shift)) >= 2]
    if any(hi >= next_lo or start + hi - lo >= next_start
           for (lo, hi, start), (next_lo, _, next_start) in zip(ranges, ranges[1:])):
        raise ValueError("Overlapping reference alignments")
    for lo, hi, start in ranges:
        print(f"    (0x{lo:04x}, 0x{hi:04x}, 0x{start:04x}),")


if __name__ == "__main__":
    main()
