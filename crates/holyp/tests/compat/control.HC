// expect: 012 in-range
I64 i = 0;
while (i < 3) {
  Print("%d", i);
  i++;
}
" ";
I64 n = 6;
switch (n) {
  case 4...7: "in-range\n"; break;
  default: "out\n";
}
