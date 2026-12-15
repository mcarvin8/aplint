// PMD: Global Boolean parameter should cause violation (1)
global class Foo1 {
    global static void bar(Boolean b) {  // expect: AL306
        if (b) {
            // do something
        }
    }
}
// PMD: Public Boolean parameter should cause violation (1)
public class Foo2 {
    public static void bar(Boolean b) {  // expect: AL306
        if (b) {
            // do something
        }
    }
}
// PMD: Case insensitive type declaration of Boolean parameter should cause violation (1)
public class Foo3 {
    public static void bar(BoOlEaN b) {  // expect: AL306
        if (b) {
            // do something
        }
    }
}
// PMD: Protected Boolean parameter should not cause violation (0)
public class Foo4 {
    protected void bar(Boolean b) {
        if (b) {
            // do something
        }
    }
}
// PMD: Private Boolean parameter should not cause violation (0)
public class Foo5 {
    private void bar(Boolean b) {
        if (b) {
            // do something
        }
    }
}
// Extra case, checked against PMD 7.30.0.
public class D1 {
    public Boolean pb { get; set; }  // expect: AL306
    global Boolean gb { get; set; }  // expect: AL306
    public D1(Boolean b) { }  // expect: AL306
    public void m(Boolean a, Integer i, boolean c) { }  // expect: AL306, AL306
    global void g(System.Boolean s) { }
    void d(Boolean x) { }
    public static void s(Boolean y) { }  // expect: AL306
    webservice static void w(Boolean z) { }
    public Integer f1, f2;
    public static Integer sf;
    public final Integer ff = 1;
    global Integer gf;
    public static final Integer C = 1;
    private Integer pf;
    public Integer prop { get; set; }
    public static Integer sprop { get; set; }
    Integer dp { get; set; }
    public static void pm() { }
    public override String toString() { return ''; }
    public class Inner { public Integer a; public void x() {} }
    public interface I { void im(Boolean q); }  // expect: AL306
    public enum E { A }
}
// Extra case, checked against PMD 7.30.0.
public class X3 {
    public Boolean pb { get; private set; }
    private Boolean qb { get; public set; }  // expect: AL306
    interface J { void jm(Boolean q); }  // expect: AL306
    public Boolean rb { get; }
}
