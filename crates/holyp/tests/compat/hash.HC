// expect: 17 -1
#include "Prelude.HC"
HashTable ht;
I64 i;
U8 *k;
HashInit(&ht, 4);
for (i = 0; i < 8; i++) {
  k = StrPrint("%d", i);
  HashAdd(&ht, k, i + 10);
}
Print("%d %d\n", HashFind(&ht, "7"), HashRem(&ht, "0") ? HashFind(&ht, "0", -1) : 0);
