// A singly linked list built from a class, with MAlloc and Free.
class Node {
  Node *next;
  I64 val;
};

Node *Push(Node *head, I64 v) {
  Node *n = MAlloc(sizeof(Node));
  n->val = v;
  n->next = head;
  return n;
}

I64 Sum(Node *n) {
  I64 s = 0;
  while (n) { s += n->val; n = n->next; }
  return s;
}

U0 FreeAll(Node *n) {
  Node *next;
  while (n) { next = n->next; Free(n); n = next; }
}

Node *head = NULL;
I64 i;
for (i = 1; i <= 5; i++) head = Push(head, i * i);
"sum = %d\n", Sum(head);
FreeAll(head);
