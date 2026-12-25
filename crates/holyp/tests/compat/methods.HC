// expect: 25
class Point {
  I64 x;
  I64 y;
  I64 Len2() {
    return x * x + y * y;
  }
};
Point p;
p.x = 3;
p.y = 4;
Print("%d\n", p.Len2);
