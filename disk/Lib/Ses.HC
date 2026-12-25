// Hazır ses efektleri. Müzik çalarken de kullanılır, oyunu bekletmez.
U0 Beep()   { Sweep(880, 880, 120); }
U0 Coin()   { Sweep(988, 988, 70); Sweep(1319, 1319, 220); }
U0 Jump()   { Sweep(220, 880, 140); }
U0 Laser()  { Sweep(1800, 200, 180); }
U0 Error()  { Sweep(160, 160, 120); Sweep(0, 0, 40); Sweep(120, 120, 200); }
U0 Boom()
{
  I64 i;
  for (i = 0; i < 30; i++)
    Sweep(40 + Rand % (400 - i * 12), 40, 15);
}
