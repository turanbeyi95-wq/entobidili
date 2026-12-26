import re
import sys

for s in sys.stdin.read().split("\n")[:-1]:
    s = re.sub(r"\[not:[^\]]*\]", "", s)
    s = re.sub(r"\b(?:0 ?)?5[0-9]{2} ?[0-9]{3} ?[0-9]{2} ?[0-9]{2}\b", "***", s)
    s = re.sub(r" +", " ", s)
    s = re.sub(r" ([,.!?])", r"\1", s)
    print(s.strip(" "))
