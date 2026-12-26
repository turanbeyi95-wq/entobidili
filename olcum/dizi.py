def main():
    toplam = 0
    for tur in range(10):
        d = []
        for i in range(1000000):
            d.append(i)
        for x in d:
            toplam += x
    print(toplam)
main()
