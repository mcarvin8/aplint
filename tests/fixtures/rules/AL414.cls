// PMD: Failure Case: Inaccessible private AuraEnabled getter (1)
public class Foo1 {
    @AuraEnabled
    public Integer counter { private get; set; } // Violating - Private getter is inaccessible to Lightning components  // expect: AL414
}
// PMD: Failure Case: Inaccessible protected AuraEnabled getter (1)
public class Foo2 {
    @AuraEnabled
    public Integer counter { protected get; set; } // Violating - Protected getter is inaccessible to Lightning components  // expect: AL414
}
// PMD: Success Case: Inaccessible AuraEnabled getter (0)
public class Foo3 {
    @AuraEnabled
    public Integer counter { get; set; } // Compliant - Public getter is accessible to Lightning components
}
// Extra case, checked against PMD 7.30.0.
public class Q1 {
    public class Database { }
    public enum Schema { A }
    @Bogus public enum E2 { A }
    @Bogus Integer f1, f2;
    @AuraEnabled public Integer p1 { private get; private set; }  // expect: AL414
    @AuraEnabled public Integer p2 { get { return 1; } private set; }
    @auraenabled public Integer p3 { protected get { return 1; } }  // expect: AL414
    @AuraEnabled public static Integer p4 { private get; }  // expect: AL414
    public Integer p5 { private get; }
    public Integer p6 { get { } set { } }
    @Bogus
    @AlsoBogus
    public void m() {
        if (x) { } else { }
        if (x) foo();
        for (Integer i = 0; i < 1; i++) { }
        while (x) { }
        try { } catch (Exception e) { } finally { }
        { }
        { foo(); }
    }
    public Q1() { }
    private Q1(Integer a) { }
    static { }
    { }
    public void n() {
        // comment only
    }
    @IsTest
    static void t() { }
    public override void o() {}
    protected virtual void v() {}
}
