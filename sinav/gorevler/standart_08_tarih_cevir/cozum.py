import re
import sys

D = re.compile(r"(?<![^\W])(?P<g>[0-9]{1,2})\.(?P<a>[0-9]{1,2})\.(?P<y>[0-9]{4})(?!\w)")
for s in sys.stdin.read().splitlines():
    print(D.sub(lambda e: f"{e['y']}-{int(e['a']):02d}-{int(e['g']):02d}", s))
