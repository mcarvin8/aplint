// PMD: Class with nonexistent annotation (1)
@NonExistentStupidity public class Foo1 {  // expect: AL411
}
// PMD: Interface with nonexistent annotation (1)
@NonExistentStupidity public interface Foo {  // expect: AL411
}
// PMD: Method with non existent annotation (1)
public class Foo3 {
    @NonExistentStupidity public Integer bar() {  // expect: AL411
    }
}
// PMD: Property with non existent annotation (1)
public class Foo4 {
    @NonExistentStupidity public Integer myProp {get; set;}  // expect: AL411
}
// PMD: Field with non existent annotation (1)
public class Foo5 {
    @NonExistentStupidity public Integer myField;  // expect: AL411
}
// PMD: Valid annotations are not flagged (0)
@IsTest
public class Foo6 {
    @Future
    @Deprecated
    public Integer bar() {
    }
}
// PMD: Valid annotations are not flagged (TestVisible) (0)
public class Foo7 {
    @TestVisible
    public Integer bar() {
    }
}
// PMD: NPE for enum values (#4722) (0)
public class MyClass {
    public enum MyEnum { A, B }
}
// Extra case, checked against PMD 7.30.0.
public class Q1 {
    public class Database { }
    public enum Schema { A }
    @Bogus public enum E2 { A }  // expect: AL411
    @Bogus Integer f1, f2;  // expect: AL411, AL411
    @AuraEnabled public Integer p1 { private get; private set; }
    @AuraEnabled public Integer p2 { get { return 1; } private set; }
    @auraenabled public Integer p3 { protected get { return 1; } }
    @AuraEnabled public static Integer p4 { private get; }
    public Integer p5 { private get; }
    public Integer p6 { get { } set { } }
    @Bogus
    @AlsoBogus
    public void m() {  // expect: AL411, AL411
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
