// expect: 1 Hello hello 500 600
// String literals are allocated once per chunk constant, reused, and safe after Free().
I64 i, same = 1;
U8 *first = "loop";
for (i = 0; i < 100; i++) {
  if ("loop" != first)
    same = 0;
}
U8 *m = "hello";
m[0] = 'H';
Print("%d %s ", same, "hello");
Free(m);
Print("%s ", "hello");

U8 *buf = MAlloc(16);
I64 n = 0;
for (i = 0; i < 100; i++) {
  StrCpy(buf, "hello");
  n += StrLen(buf);
}
Free(buf);

I64 Sum(...) {
  I64 j, t = 0;
  for (j = 0; j < argc; j++)
    t += argv[j];
  return t;
}
I64 s = 0;
for (i = 0; i < 100; i++)
  s += Sum(1, 2, 3);
Print("%d %d\n", n, s);
