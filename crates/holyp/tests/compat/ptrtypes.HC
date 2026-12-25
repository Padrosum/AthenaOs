// expect: -3 -3|-4 -4|-5|-6|1 -7|-3|4294967295 250|1.50 2.50|2.75|3.50 -2 1|7.00 3|4.50 5.50|5.50 6.50|6|0.75 3.00
// Loads and stores through pointers, arrays and fields keep sign and F64.
I32 *h = MAlloc(16); h[0] = -3; Print("%d %d|", h[0], *h);
I32 a[2]; a[1] = -4; I32 *q = a; Print("%d %d|", a[1], *(q + 1));
I16 *s = MAlloc(8); s[1] = -5; Print("%d|", s[1]);
I8 *b = MAlloc(4); *b = -6; Print("%d|", *b);
I64 *l = MAlloc(8); *l = -7; Print("%d %d|", *l < 0, *l);
U0 Show(I32 *p) { Print("%d|", p[0]); }
Show(h);
U32 *u = MAlloc(4); *u = -1; U8 *c = MAlloc(4); *c = -6; Print("%d %d|", *u, *c);
F64 *f = MAlloc(16); f[0] = 1.5; Print("%.2f %.2f|", f[0], *f + 1.0);
F64 v[4]; v[2] = 2.5; v[2] += 0.25; Print("%.2f|", v[2]);
class P { F64 x; I32 k; I64 z; F64 Twice() { return x * 2; } };
P o, *p = &o; p->x = 3.5; o.k = -2; o.z = -9; Print("%.2f %d %d|", p->x, p->k, o.z < 0);
f[1] = 7; l[0] = 3.9; Print("%.2f %d|", f[1], l[0]);
F64 g = 4.5, *r = &g; Print("%.2f ", *r); (*r)++; Print("%.2f|", g);
Print("%.2f ", (*r)++); Print("%.2f|", *r);
o.x = 3; Print("%d|", o.Twice);
U0 Loc() { F64 m[2]; m[0] = 0.75; m[1] = m[0] * 4; F64 *t = m; Print("%.2f %.2f\n", *t, t[1]); }
Loc;
