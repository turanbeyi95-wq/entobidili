def main():
    h = {}
    for i in range(1000000):
        h[i] = i * 2
    t = 0
    for i in range(1000000):
        t += h[i]
    print(t)
    m = {}
    for i in range(200000):
        m[f"k{i % 1000}"] = i
    print(len(m))
main()
