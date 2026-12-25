// expect: 2 0
#include "Prelude.HC"
U8 *td = GetEnv("TMPDIR");
U8 *a, *b;
if (!td) td = GetEnv("TEMP");
if (!td) td = GetEnv("TMP");
if (!td) td = "/tmp";
a = StrPrint("%s/holyp_v110_a.txt", td);
b = StrPrint("%s/holyp_v110_b.txt", td);
FileWrite(a, "hi", 2);
FileCopy(a, b);
Print("%d %d\n", FileSize(b), FileDel(a) + FileDel(b));
