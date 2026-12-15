// PMD: all is well (0)
public class Foo1 {
    final static Integer CONSTANT_FIELD;
    final Integer finalField;
    static Integer staticField;
    Integer instanceField;
    enum FooEnum {
        DEFAULT
    }
}
// PMD: default is all caps for constants, camel case for others (4)
public class Foo2 {
    final static Integer constantField;  // expect: AL208
    final Integer FINAL_FIELD;  // expect: AL208
    static Integer STATIC_FIELD;  // expect: AL208
    Integer INSTANCE_FIELD;  // expect: AL208
}
// PMD: enum default is all caps and underscores (1)
public class Foo3 {
    enum FooEnum {
        default  // expect: AL208
    }
}
// PMD: ignores properties (0)
public class Foo4 {
    Integer BAR { get; set; }
}
// PMD: field declaration and initialization separated (1)
public class Foo5 {
    final static Integer constantField =  // expect: AL208
        1;
}
// Extra case, checked against PMD 7.30.0.
public class P1 {
    @auraenabled public Integer qq { get; set; }
    @AuraEnabled public static Integer SS { get; set; }
    static final Integer x = 1;  // expect: AL208
    public P1() {
        for (Account ACC : accs) {}
        for (Integer II = 0; II < 1; II++) {}
        try {} catch (Exception EX) {}
        Integer A, B;
    }
    public void m(Integer X_Y) {}
    public Integer late1, late2;
    interface I { void m(Integer ZZ); }
    public Integer prop { get; set { Integer LV = value; } }
    transient Integer T_T;  // expect: AL208
    @testvisible
    Integer okField;
    @TESTVISIBLE static void tv() {}
    @isTest static void t2() {}
    @IsTest(SeeAllData=true) static void t3() {}
    @suppressWarnings('PMD') static void t4() {}
    public enum E2 { aa, B_B }  // expect: AL208
}
// Extra case, checked against PMD 7.30.0.
public class P2 {
    public enum E1 { X }
    public Integer f1;
    interface I2 { }
    public Integer f2;
    public class Inner { void z() {} }
    public Integer f3;
    final Integer FF = 1;  // expect: AL208
    static Integer s1, S_2;  // expect: AL208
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
        Integer F_4;  // expect: AL208
    }
}
