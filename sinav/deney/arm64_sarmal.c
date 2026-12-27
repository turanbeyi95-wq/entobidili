/* Rastgele sınamaları arm64 çıktısıyla koşturan sarmal. Sınama betikleri değişmeden kullanılır:
 *   sinav/deney/arm64_sarmal.sh target/release/entobi target/entobi-arm64
 *   ENTOBI=$PWD/target/entobi-arm64 python3 sinav/deney/yerel_bulanik.py 1000 1
 * Sarmal tek dosyadır, kapalı kutulara da böyle girer: bu program + taşıdığı ikili + 8 bayt boy + tür ("ENTA" entobi, "ENTP" arm64 programı).
 * entobi sarmalı `derle`ye `--hedef arm64` ekler ve çıkan programı da sarar; program sarmalı onu öykünücüde (qemu-user) açar. */
#define _GNU_SOURCE
#include <fcntl.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <sys/stat.h>
#include <sys/wait.h>
#include <unistd.h>

extern char **environ;

static void dur(const char *n) { fprintf(stderr, "arm64 sarmalı: "); perror(n); exit(126); }

static char *oku(const char *yol, size_t *n) {
    int f = open(yol, O_RDONLY | O_CLOEXEC);
    struct stat s;
    if (f < 0 || fstat(f, &s)) dur(yol);
    char *v = mmap(0, s.st_size, PROT_READ, MAP_PRIVATE, f, 0);
    if (v == MAP_FAILED) dur("mmap");
    close(f);
    *n = s.st_size;
    return v;
}

static void yaz(int f, const char *v, size_t n) {
    while (n) {
        ssize_t k = write(f, v, n);
        if (k <= 0) dur("yazma");
        v += k, n -= k;
    }
}

int main(int argc, char **argv) {
    size_t n, boy;
    char *ben = oku("/proc/self/exe", &n);
    memcpy(&boy, ben + n - 12, 8);
    size_t bas = n - 12 - boy;
    int entobi = !memcmp(ben + n - 4, "ENTA", 4);
    /* Taşınan ikili bellekte bir dosyaya açılır. Yüksek tanıtıcı: programın gördüğü 3, 4, … değişmesin. */
    int g = memfd_create("p", 0), m = fcntl(g, F_DUPFD, 900);
    if (m < 0) dur("memfd");
    close(g);
    yaz(m, ben + bas, boy);
    char yol[32];
    snprintf(yol, sizeof yol, "/proc/self/fd/%d", m);
    char **a = calloc(argc + 4, sizeof *a);
    if (!entobi) {
        a[0] = "qemu-aarch64";
        a[1] = "-0", a[2] = argv[0], a[3] = yol;
        a = realloc(a, (argc + 5) * sizeof *a);
        for (int i = 1; i <= argc; i++) a[3 + i] = argv[i];
        execvp(a[0], a);
        dur("qemu-aarch64");
    }
    memcpy(a, argv, argc * sizeof *a);
    if (argc < 2 || strcmp(argv[1], "derle")) {
        fcntl(m, F_SETFD, FD_CLOEXEC);
        execve(yol, a, environ);
        dur("entobi");
    }
    a[argc] = "--hedef", a[argc + 1] = "arm64";
    /* "bu bilgisayarda çalışmaz" notu ayıklanır: sınamalar `derle`nin iletisini olduğu gibi karşılaştırır. */
    int b[2];
    if (pipe(b)) dur("pipe");
    pid_t c = fork();
    if (!c) {
        dup2(b[1], 2), close(b[0]), close(b[1]);
        execve(yol, a, environ);
        dur("entobi");
    }
    close(b[1]);
    FILE *f = fdopen(b[0], "r");
    char *s = 0;
    size_t k = 0;
    while (getline(&s, &k, f) > 0)
        if (strncmp(s, "not: program arm64", 18)) fputs(s, stderr);
    int d;
    waitpid(c, &d, 0);
    if (!WIFEXITED(d) || WEXITSTATUS(d)) return WIFEXITED(d) ? WEXITSTATUS(d) : 125;
    const char *kaynak = 0, *cikti = 0;
    for (int i = 2; i < argc; i++) {
        if (!strcmp(argv[i], "-o") && i + 1 < argc) cikti = argv[++i];
        else if (argv[i][0] != '-') kaynak = argv[i];
    }
    if (!cikti) {
        char *x = strdup(kaynak);
        size_t u = strlen(x);
        if (u > 4 && !strcmp(x + u - 4, ".ent")) x[u - 4] = 0;
        cikti = x;
    }
    size_t pn;
    char *p = oku(cikti, &pn), *gecici;
    if (asprintf(&gecici, "%s.sar", cikti) < 0) dur("asprintf");
    int o = open(gecici, O_WRONLY | O_CREAT | O_TRUNC | O_CLOEXEC, 0755);
    if (o < 0) dur(gecici);
    yaz(o, ben, bas), yaz(o, p, pn), yaz(o, (char *)&pn, 8), yaz(o, "ENTP", 4);
    if (close(o) || rename(gecici, cikti)) dur(cikti);
    return 0;
}
