// expect: 25 16 8
class Point {
  I64 x;
  I64 y;
};
Point p;
p.x = 3;
p.y = 4;
Print("%d %d %d\n", p.x * p.x + p.y * p.y, sizeof(Point), offset(Point.y));
