// expect: AAA 16 9
U8 *s = MAlloc(16);
MemSet(s, 'A', 3);
s[3] = 0;
I64 x = 7;
I64 *p = &x;
*p = 9;
Print("%s %d %d\n", s, MSize(s), *p);
Free(s);
