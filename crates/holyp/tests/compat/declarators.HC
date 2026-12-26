// expect: 98 98|200 1|-3 2.50|99 7|65 66 9|3 6
// Each name after a comma has its own stars.
U8 *a = "abc", *b = "abd"; Print("%d %d|", a[1], b[1]);
U8 *p = a, c = 200; Print("%d %d|", c, sizeof(c));
I32 *h = MAlloc(8), **hh = &h; h[1] = -3; F64 *f = MAlloc(8), g = 2.5; *f = g; Print("%d %.2f|", (*hh)[1], *f);
U0 Loc() { U8 *s = "xc", *t = s + 1, n = 7; Print("%d %d|", *t, n); }
Loc;
class Pair { U8 *x, *y, z; };
Pair q; q.x = "A"; q.y = "B"; q.z = 9; Print("%d %d %d|", *q.x, *q.y, q.z);
I64 v[3]; v[0] = 1; v[1] = 2; v[2] = 3; I64 sum = 0, *last;
for (I64 *i = v, *e = v + 3; i < e; i++) { sum += *i; last = i; }
Print("%d %d\n", *last, sum);
