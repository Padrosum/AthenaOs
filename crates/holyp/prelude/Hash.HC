class HashEntry {
  U8 *key;
  I64 val;
};

class HashTable {
  I64 cap;
  I64 used;
  HashEntry *tab;
};

I64 HashStr(U8 *s)
{
  I64 h = 5381, i, c;
  for (i = 0; ; i++) {
    c = s[i];
    if (!c) break;
    h = h * 33 + c;
  }
  if (h < 0)
    h = -h;
  return h;
}

U0 HashInit(HashTable *h, I64 cap)
{
  if (cap < 4)
    cap = 4;
  h->cap = cap;
  h->used = 0;
  h->tab = MAlloc(cap * sizeof(HashEntry));
  MemSet(h->tab, 0, cap * sizeof(HashEntry));
}

Bool HashPlace(HashTable *h, U8 *key, I64 val, Bool copy)
{
  I64 i, beg, idx;
  U8 *k;
  beg = HashStr(key) % h->cap;
  for (i = 0; i < h->cap; i++) {
    idx = (beg + i) % h->cap;
    k = h->tab[idx].key;
    if (!k || k == 1) {
      if (copy)
        h->tab[idx].key = StrNew(key);
      else
        h->tab[idx].key = key;
      h->tab[idx].val = val;
      h->used++;
      return TRUE;
    }
    if (!StrCmp(k, key)) {
      h->tab[idx].val = val;
      return TRUE;
    }
  }
  return FALSE;
}

U0 HashGrow(HashTable *h)
{
  I64 old_cap = h->cap, i, new_cap;
  HashEntry *old = h->tab;
  new_cap = old_cap * 2;
  if (new_cap < 8)
    new_cap = 8;
  h->cap = new_cap;
  h->used = 0;
  h->tab = MAlloc(new_cap * sizeof(HashEntry));
  MemSet(h->tab, 0, new_cap * sizeof(HashEntry));
  for (i = 0; i < old_cap; i++) {
    if (old[i].key && old[i].key != 1)
      HashPlace(h, old[i].key, old[i].val, FALSE);
  }
  Free(old);
}

U0 HashAdd(HashTable *h, U8 *key, I64 val)
{
  if (h->used * 2 >= h->cap)
    HashGrow(h);
  if (!HashPlace(h, key, val, TRUE)) {
    HashGrow(h);
    HashPlace(h, key, val, TRUE);
  }
}

I64 HashFind(HashTable *h, U8 *key, I64 def = 0)
{
  I64 i, beg, idx;
  U8 *k;
  beg = HashStr(key) % h->cap;
  for (i = 0; i < h->cap; i++) {
    idx = (beg + i) % h->cap;
    k = h->tab[idx].key;
    if (!k)
      return def;
    if (k == 1)
      goto next;
    if (!StrCmp(k, key))
      return h->tab[idx].val;
next:
  }
  return def;
}

Bool HashRem(HashTable *h, U8 *key)
{
  I64 i, beg, idx;
  U8 *k;
  beg = HashStr(key) % h->cap;
  for (i = 0; i < h->cap; i++) {
    idx = (beg + i) % h->cap;
    k = h->tab[idx].key;
    if (!k)
      return FALSE;
    if (k == 1)
      goto next;
    if (!StrCmp(k, key)) {
      Free(k);
      h->tab[idx].key = 1;
      h->tab[idx].val = 0;
      h->used--;
      return TRUE;
    }
next:
  }
  return FALSE;
}
