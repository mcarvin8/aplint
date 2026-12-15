public class N1 {
    Integer f1;
    Integer f2, f3;
    public Integer p1 { get; set; }
    public Integer p2 { get { return 1; } set { f1 = value; } }
    static { foo(); }
    { bar(); }
    public N1() { }
    public N1(Integer a, List<String> b) { this(); }
    public void dml(Account a) {
        insert a;
        update a;
        Database.insert(a);
        List<Account> l = [SELECT Id FROM Account];
        for (Account x : l) { }
        for (Integer i = 0, j = 1; i < 1; i++) { continue; }
        System.runAs(u) { foo(); }
        x++;
        a.Name = 'x';
        if (a) { } else if (b) { } else { }
        if (a) { } else { if (b) { } }
        try { } catch (Exception e) { } finally { }
        try { foo(); } catch (Exception e) { throw e; }
        switch on x { when 1 { } when Account acc { } when else { break; } }
        return;
    }
    abstract void abs();
    interface I { void m(); Integer n(String s); }
    enum E { A, B }
    class Inner { void z() { return; } }
}
