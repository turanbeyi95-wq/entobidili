def main():
    d = []
    x = 12345
    for i in range(1000000):
        x = (x * 1103515245 + 12345) % 2147483648
        d.append(x)
    d.sort()
    print(d[0], d[500000], d[-1])
main()
