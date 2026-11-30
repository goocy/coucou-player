"""Replaces the lines of a file from the first line starting with <start> up to (not including) the first later line
starting with <end> by the contents of <block file>. Each marker must occur exactly once.

Usage: python splice.py <file> <block file> <start> <end>
"""
import sys

path, block_path, start, end = sys.argv[1:5]
with open(path, encoding='utf-8') as f:
    lines = f.read().split('\n')
with open(block_path, encoding='utf-8') as f:
    block = f.read().rstrip('\n').split('\n')
starts = [i for i, l in enumerate(lines) if l.startswith(start)]
ends = [i for i, l in enumerate(lines) if l.startswith(end)]
assert len(starts) == 1, 'start marker found {} times'.format(len(starts))
assert len(ends) == 1, 'end marker found {} times'.format(len(ends))
assert starts[0] < ends[0], 'end marker before start marker'
out = lines[:starts[0]] + block + lines[ends[0]:]
with open(path, 'w', encoding='utf-8', newline='\n') as f:
    f.write('\n'.join(out))
print('replaced lines {}..{} with {} lines'.format(starts[0] + 1, ends[0], len(block)))
