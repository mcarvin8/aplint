public class AL602 { // expect: AL602
    public void m(Account a) { insert a; }
    public class InnerNoDml { void m() { } }
    public class InnerDml { void m(Account a) { Database.update(a); } } // expect: AL602
    public with sharing class InnerShared { void m(Account a) { update a; } }
}
