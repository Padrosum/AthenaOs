I64 DirLineCnt(U8 *listing)
{
  I64 n = 0, i = 0;
  if (!listing || !listing[0])
    return 0;
  n = 1;
  while (listing[i]) {
    if (listing[i] == '\n' && listing[i + 1])
      n++;
    i++;
  }
  return n;
}

I64 EnsureDir(U8 *path)
{
  if (IsDir(path))
    return 0;
  return MkDir(path);
}

I64 FileCopy(U8 *src, U8 *dst)
{
  return Copy(src, dst);
}

I64 FileMove(U8 *src, U8 *dst)
{
  return Move(src, dst);
}

I64 FileDel(U8 *path)
{
  return Del(path);
}
