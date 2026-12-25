// expect: 44 -1 200 1 0|1 0 1 0|7 9|3|10 20 30 60|3 5|12|1 1|9 2|caught 5|55
// Operands and widths where the VM's fast path must match the general one.
I8 a = 300; I8 b = 255; U8 c = 200; Bool t = 5; U16 w = 65536;
Print("%d %d %d %d %d|", a, b, c, t, w);
F64 nan = Sqrt(-1.0);
Print("%d %d %d %d|", nan <= 1.0, nan < 1.0, nan >= 1.0, nan > 1.0);
I64 Two(I64 x, I64 y = 9) { return x * 0 + y; }
Print("%d %d|", Two(1, 7), Two(1));
I64 Half(F64 f) { I64 n = f; return n; }
Print("%d|", Half(3.9));
I64 g[4], i, sum = 0;
for (i = 0; i < 3; i++) { g[i] = (i + 1) * 10; sum += g[i]; }
Print("%d %d %d %d|", g[0], g[1], g[2], sum);
I32 *h = MAlloc(16);
h[0] = 3; h[1] = 5;
Print("%d %d|", h[0], h[1]);
I64 fp = &Two;
Print("%d|", fp(4, 12));
U64 big = 0xFFFFFFFFFFFFFFFF;
Print("%d %d|", big > 1, big >> 63);
U0 Swap(I64 *p, I64 *q) { I64 s = *p; *p = *q; *q = s; }
I64 m = 2, n = 9;
Swap(&m, &n);
Print("%d %d|", m, n);
U0 Deep(I64 d) { I64 pad[8]; pad[0] = d; if (!pad[0]) throw(5); Deep(d - 1); }
try Deep(40); catch { Print("caught %d|", except_ch); }
I64 R(I64 k) { if (k <= 0) return 0; return k + R(k - 1); }
Print("%d\n", R(10));
