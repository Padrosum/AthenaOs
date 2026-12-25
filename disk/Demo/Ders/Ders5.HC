// Ders 5: işlevler
I64 Kare(I64 x)
{
  return x * x;
}

U0 Cizgi(I64 boy)
{
  I64 i;
  for (i = 0; i < boy; i++)
    "-";
  "\n";
}

Cizgi(20);
"5'in karesi %d\n", Kare(5);
"9'un karesi %d\n", Kare(9);
Cizgi(20);
