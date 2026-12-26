import re
import sys

g = {}
for e in re.finditer(r"[a-zA-Z0-9._-]+@[a-zA-Z0-9-]+(?:\.[a-zA-Z]{2,})+", sys.stdin.read()):
    g[e.group().lower()] = 1
print(*g, f"toplam: {len(g)}", sep="\n")
