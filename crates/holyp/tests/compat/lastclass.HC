// expect: Point
class Point {
  I64 x;
};
U0 Show(Point *p, U8 *name = lastclass)
{
  Print("%s\n", name);
}
Point q;
Show(&q);
