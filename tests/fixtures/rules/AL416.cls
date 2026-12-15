// PMD: Shadows a class in the System namespace (1)
public class Database {  // expect: AL416
}
// PMD: Shadows an enum in the System namespace (1)
public class AccessType {  // expect: AL416
}
// PMD: Shadows an interface in the System namespace (1)
public class Callable {  // expect: AL416
}
// PMD: No shadowing (0)
public class FooBar{
}
// PMD: Shadows a class in the Schema namespace (1)
public class DataCategory { }  // expect: AL416
// PMD: Shadows an enum in the Schema namespace (1)
public class DisplayType { }  // expect: AL416
// Extra case, checked against PMD 7.30.0.
public class Q1 {
    public class Database { }
    public enum Schema { A }
    @Bogus public enum E2 { A }
    @Bogus Integer f1, f2;
    @AuraEnabled public Integer p1 { private get; private set; }
    @AuraEnabled public Integer p2 { get { return 1; } private set; }
    @auraenabled public Integer p3 { protected get { return 1; } }
    @AuraEnabled public static Integer p4 { private get; }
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
// Extra case, checked against PMD 7.30.0.
public interface Callable { }  // expect: AL416
// Extra case, checked against PMD 7.30.0.
public enum DisplayType { A }  // expect: AL416
