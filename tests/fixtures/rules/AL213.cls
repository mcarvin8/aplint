// PMD: Does not warn if there are no methods (0)
class Foo1 {
    public Integer thisIsOkay;
}
// PMD: Does warn if a field is after a method (1)
class Foo2 {
    public void someMethod() {}
    public Integer thisIsNotOkay;  // expect: AL213
}
// PMD: Warns if field is after constructor (1)
class Foo3 {
    public Foo(Integer someValue) {
        someField = someValue;
    }
    private Integer someField;  // expect: AL213
}
// PMD: Warns only for fields after the first method declaration (1)
class Foo4 {
    private Integer thisFieldIsOkay;
    public Foo(Integer someValue) {
        someField = someValue;
    }
    private Integer thisFieldIsNotOkay;  // expect: AL213
}
// PMD: Warns for fields defined on the same line after a method (1)
class Foo5 {
    public Foo(Integer someValue) { someField = someValue; } private Integer thisFieldIsNotOkay;  // expect: AL213
}
// PMD: Does not warn for fields defined on the same line before a method (0)
class Foo6 {
    private Integer thisFieldIsOkay; public Foo(Integer someValue) { someField = someValue; }
}
// PMD: Allows nested classes to have fields (0)
class Foo7 {
    void bar() { }
    private class InnerFoo {
        public Integer thisIsOkay;
    }
}
// PMD: Allows nested classes to have fields (1)
class Foo8 {
    void bar() { }
    private class InnerFoo {
        public Integer thisIsOkay;
        public void bar() {}
        public Integer thisIsNotOkay;  // expect: AL213
    }
}
// PMD: Fields should go before inner classes too (1)
class Foo9 {
    private class InnerFoo {}
    public Integer thisIsNotOkay;  // expect: AL213
}
// PMD: Fields can come after properties (properties are field-like) (0)
class Foo10 {
    public Integer someProperty { get; }
    public Integer thisIsOkay;
}
// PMD: Fields should go before block statements (1)
class Foo11 {
    {
        System.debug('Hello');
    }
    public Integer thisIsNotOkay;  // expect: AL213
}
// PMD: Fields should go before static block statements (1)
class Foo12 {
    static {
        System.debug('Hello');
    }
    public Integer thisIsNotOkay;  // expect: AL213
}
// PMD: Report field declaration instead of initializer (1)
class Foo13 {
    public void someMethod() {}
    public Integer thisIsNotOkay =  // <--- this line should be reported  // expect: AL213
        1;  // and not that
}
// PMD: Issue #6349: Properties with accessors are field-like declarations (0)
public class MyClass {
    public String var1 { get; set; }
    public String var2;
}
// PMD: Properties and fields can be intermixed (0)
class Foo15 {
    public String prop1 { get; set; }
    private Integer field1;
    public Boolean prop2 { get; }
    private String field2;
}
// PMD: Fields should still come before methods even with properties present (1)
class Foo16 {
    public String prop1 { get; set; }
    public void someMethod() {}
    public Integer thisIsNotOkay;  // expect: AL213
}
// PMD: Complex mix of properties and fields before methods is valid (0)
class Foo17 {
    public String prop1 { get; set; }
    private Integer field1;
    public Boolean prop2 { get; }
    private String field2;
    public void someMethod() {}
}
// PMD: Properties can come before regular fields (0)
class Foo18 {
    public String prop1 { get; set; }
    public Integer field1;
}
// PMD: Fields before methods is valid (0)
class Foo19 {
    public Integer field1;
    public String aMethod() {
        return 'A';
    }
}
// PMD: Methods before fields triggers violation (1)
class Foo20 {
    public String aMethod() {
        return 'A';
    }
    public Integer field1;  // expect: AL213
}
// PMD: Property declaration after method is ok (0)
class Foo21 {
    public String aMethod() { return 'A'; }
    public Integer prop1 { get; set; }
}
// Extra case, checked against PMD 7.30.0.
public class P1 {
    @auraenabled public Integer qq { get; set; }
    @AuraEnabled public static Integer SS { get; set; }
    static final Integer x = 1;
    public P1() {
        for (Account ACC : accs) {}
        for (Integer II = 0; II < 1; II++) {}
        try {} catch (Exception EX) {}
        Integer A, B;
    }
    public void m(Integer X_Y) {}
    public Integer late1, late2;  // expect: AL213, AL213
    interface I { void m(Integer ZZ); }
    public Integer prop { get; set { Integer LV = value; } }
    transient Integer T_T;  // expect: AL213
    @testvisible
    Integer okField;  // expect: AL213
    @TESTVISIBLE static void tv() {}
    @isTest static void t2() {}
    @IsTest(SeeAllData=true) static void t3() {}
    @suppressWarnings('PMD') static void t4() {}
    public enum E2 { aa, B_B }
}
// Extra case, checked against PMD 7.30.0.
public class P2 {
    public enum E1 { X }
    public Integer f1;
    interface I2 { }
    public Integer f2;
    public class Inner { void z() {} }
    public Integer f3;  // expect: AL213
    final Integer FF = 1;  // expect: AL213
    static Integer s1, S_2;  // expect: AL213, AL213
}
// Extra case, checked against PMD 7.30.0.
public class P6 {
    interface I { void m(); }
    public Integer f1;
    public enum E { A }
    Integer f2;
    public class Inner {
        Integer f3;
        void x() {}
        Integer F_4;  // expect: AL213
    }
}
