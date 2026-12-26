import re
import sys

D = re.compile(r"\[([0-9]{2}:[0-9]{2}):[0-9]{2}\] +(BİLGİ|UYARI|HATA) +([\w-]+): *([^ ].*)")
say = {"BİLGİ": 0, "UYARI": 0, "HATA": 0, "bozuk": 0}
for s in sys.stdin.read().split("\n")[:-1]:
    e = D.fullmatch(s)
    if not e:
        say["bozuk"] += 1
        continue
    say[e[2]] += 1
    if e[2] == "HATA":
        print(f"{e[1]} {e[3]} | {e[4]}")
for k, v in say.items():
    print(f"{k}: {v}")
