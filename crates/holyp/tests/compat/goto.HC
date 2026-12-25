// expect: 01
I64 i;
for (i = 0; i < 3; i++) {
  if (i == 2)
    goto skip;
  Print("%d", i);
skip:
}
"\n";
