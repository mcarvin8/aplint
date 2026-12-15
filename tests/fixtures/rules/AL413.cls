// PMD: Failure case: Empty Statement Block (1)
public class Foo1 {
    public void foo() {  // expect: AL413
    }
    public abstract void bar() {}
}
// PMD: Success case: Empty Statement Block (0)
public class Foo2 {
    public void foo() {
        system.debug(1);
    }
    public abstract void bar() {}
}
// PMD: #760 - false positive on non existing else block (0)
public class Foo3 {
    public void foo() {
        if (something) {
            system.debug(1);
        }
    }
}
// PMD: #760 - is reported on existing else block (1)
public class Foo4 {
    public void foo() {
        if (something) {
            system.debug(1);
        } else {  // expect: AL413
        }
    }
}
// PMD: #3568 - Verify use of reportEmptyPrivateNoArgConstructor, negative test unspecified/default (1)
public class Singleton {
    private Singleton() {  // expect: AL413
    }
}
// PMD: #3568 - Verify use of reportEmptyVirtualMethod, negative test unspecified/default (1)
public abstract class AbstractBaseClass {
    public virtual void overrideMe() {  // expect: AL413
    }
}
// PMD: Empty catch blocks should not be reported (0)
public class Foo7 {
    public void myMethod() {
        try {
            println('a');
        } catch (Exception e) {
            // empty - this is a EmptyCatchBlock violation and not a EmptyStatementBlock!
        }
    }
}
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
    public Integer p6 { get { } set { } }  // expect: AL413, AL413
    @Bogus
    @AlsoBogus
    public void m() {
        if (x) { } else { }  // expect: AL413, AL413
        if (x) foo();
        for (Integer i = 0; i < 1; i++) { }  // expect: AL413
        while (x) { }  // expect: AL413
        try { } catch (Exception e) { } finally { }  // expect: AL413, AL413
        { }  // expect: AL413
        { foo(); }
    }
    public Q1() { }  // expect: AL413
    private Q1(Integer a) { }  // expect: AL413
    static { }  // expect: AL413
    { }
    public void n() {  // expect: AL413
        // comment only
    }
    @IsTest  // expect: AL413
    static void t() { }
    public override void o() {}  // expect: AL413
    protected virtual void v() {}  // expect: AL413
}
// Extra case, checked against PMD 7.30.0.
public class Q4 {
    @InvocableVariable public String recordId { get; set; }
    private Q4() {}  // expect: AL413
    public Q4(String s) {}  // expect: AL413
    public class Inner {
        @InvocableVariable public String x;
        Inner(Integer y) {}  // expect: AL413
    }
}
