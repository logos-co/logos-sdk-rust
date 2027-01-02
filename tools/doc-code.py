#!/usr/bin/env python3
"""The code in a guide against the files that it comes from.

    doc-code.py ROOT GUIDE...

A code block after a line `<!-- path/from/the/root -->` must be in that file, word for word.
"""

import re
import sys
from pathlib import Path

root = Path(sys.argv[1])
bad = found = 0
for guide in map(Path, sys.argv[2:]):
    blocks = re.finditer(r"^<!-- (\S+) -->\n```\w*\n(.*?)^```$", guide.read_text(), re.M | re.S)
    for block in blocks:
        found += 1
        file, code = block.groups()
        if code not in (root / file).read_text():
            line = guide.read_text()[: block.start()].count("\n") + 1
            print(f"{guide}:{line}: this code is not in {file}", file=sys.stderr)
            bad += 1
if not found:
    sys.exit("no code block names its file")
print(f"{found} code blocks, {bad} of them not in their files")
sys.exit(bad > 0)
