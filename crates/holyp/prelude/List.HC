class CQue {
  CQue *next;
  CQue *last;
};

U0 QueInit(CQue *e)
{
  e->next = e;
  e->last = e;
}

U0 QueIns(CQue *after, CQue *e)
{
  e->next = after->next;
  e->last = after;
  after->next->last = e;
  after->next = e;
}

U0 QueRem(CQue *e)
{
  e->next->last = e->last;
  e->last->next = e->next;
  e->next = e;
  e->last = e;
}

I64 QueCnt(CQue *head)
{
  I64 n = 0;
  CQue *e = head->next;
  while (e != head) {
    n++;
    e = e->next;
  }
  return n;
}
