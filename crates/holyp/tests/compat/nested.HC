// expect: 42
I64 F(I64 x)
{
  I64 G()
  {
    return x + 2;
  }
  return G;
}
Print("%d\n", F(40));
