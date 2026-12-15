public class M1 {
    void a1() { insert a; }
    void a2() { delete a; upsert a; undelete a; }
    void a3() { System.runAs(u) { } }
    void a4() { for (Account x : l) { } }
    void a5() { for (Integer i = 0; i < 1; i++) { } }
    void a6() { if (a) { } else if (b) { } else if (c) { } }
    void a7() { if (a) { } else if (b) { } else if (c) { } else { } }
    void a8() { switch on x { when Account acc { Integer y = 1; } } }
    void a9() { do { } while (x); }
    void b1() { Integer y = a ? 1 : 2; }
    void b2() { }
    void b3() { new Foo(); }
    void b4() { List<Account> l = [SELECT Id FROM Account]; }
    void b5() { final Integer z; }
    void b6() { if (a) foo(); else bar(); }
    void b7() { while (x) foo(); }
}
