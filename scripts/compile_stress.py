"""Compile the pinned Wiktionary stress table. No network or third-party packages."""
import argparse
import gzip
import hashlib
from pathlib import Path
from itertools import zip_longest
import re
import struct

SHA256 = "adf32b9cd1059597a14519a8f9348f9dc53e9dfb79e0e42989e884e108f41185"
VOWELS = re.compile("[аеиоуыэюя]")


def exceptions(source):
    # The parser splits hyphenated words and already stresses ё and the penultimate vowel.
    with gzip.open(source, "rt", encoding="utf-8") as lines:
        for line in lines:
            word, index = line.rstrip().split("\t")
            if not re.fullmatch("[а-я]+", word):
                continue
            vowels = VOWELS.findall(word)
            if len(vowels) < 2:
                continue
            at = int(index) - 1
            if not (0 <= at < len(word) and VOWELS.fullmatch(word[at])):
                continue
            distance = len(VOWELS.findall(word, at))
            if distance != 2:
                yield word, distance


def compile_table(source):
    # Finish each sorted prefix once. Identical suffix subgraphs share one offset.
    data = bytearray(4)
    seen = {}
    stack = [[0, []]]
    prev = ""
    count = 0

    def close_prefix():
        stress, edges = stack.pop()
        key = stress, tuple(edges)
        if key in seen:
            return seen[key]
        offset = len(data)
        seen[key] = offset
        data.extend((stress, len(edges)))
        for letter, child in edges:
            width = (child.bit_length() + 7) // 8
            data.append(ord(letter) - ord("а") + (width << 5))
            data.extend(child.to_bytes(width, "little"))
        return offset

    def unwind(common):
        while len(stack) > common + 1:
            child = close_prefix()
            letter = prev[len(stack) - 1]
            stack[-1][1].append((letter, child))

    for word, stress in exceptions(source):
        if word <= prev:
            raise ValueError(f"Unsorted input at {word}")
        common = 0
        while common < len(prev) and prev[common] == word[common]:
            common += 1
        unwind(common)
        for _ in word[common:]:
            stack.append([0, []])
        stack[-1][0] = stress
        count += 1
        prev = word
    unwind(0)
    root = close_prefix()
    struct.pack_into("<I", data, 0, root)
    print(f"{count} exceptions, {len(seen)} nodes, {len(data)} bytes")
    return data


def entries(table, node, prefix=""):
    """Read back every word in alphabetic order to catch encoding errors."""
    if table[node]:
        yield prefix, table[node]
    edge = node + 2
    for _ in range(table[node + 1]):
        tag = table[edge]
        width = tag >> 5
        letter = chr(ord("а") + (tag & 31))
        edge += 1
        child = int.from_bytes(table[edge:edge+width], "little")
        edge += width
        if not 4 <= child < node:
            raise ValueError(f"Bad edge at {node}")
        yield from entries(table, child, prefix + letter)


def verify(table, source):
    root, = struct.unpack_from("<I", table)
    for expected, actual in zip_longest(exceptions(source), entries(table, root)):
        if expected != actual:
            raise ValueError(f"Round trip failed: {expected} != {actual}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    if hashlib.sha256(args.source.read_bytes()).hexdigest() != SHA256:
        parser.error("Unexpected input SHA-256")
    table = compile_table(args.source)
    verify(table, args.source)
    with args.output.open("xb") as dest:
        dest.write(table)
    print(hashlib.sha256(table).hexdigest())
