def main():
    s = ""
    for i in range(1000000):
        s += "x"
    print(len(s))
    parcalar = []
    for i in range(200000):
        parcalar.append(f"öğe{i}")
    b = ",".join(parcalar)
    print(len(b))
main()
