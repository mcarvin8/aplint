// PMD: all is well (0)
public class Foo1 {
    public Foo() {
        final Integer finalLocalVariable;
        Integer localVariable;
    }
}
// PMD: default is camel case (2)
public class Foo2 {
    public Foo() {
        final Integer FINAL_LOCAL_VARIABLE;  // expect: AL210
        Integer LOCAL_VARIABLE;  // expect: AL210
    }
}
// Extra case, checked against PMD 7.30.0.
public class P1 {
    @auraenabled public Integer qq { get; set; }
    @AuraEnabled public static Integer SS { get; set; }
    static final Integer x = 1;
    public P1() {
        for (Account ACC : accs) {}  // expect: AL210
        for (Integer II = 0; II < 1; II++) {}  // expect: AL210
        try {} catch (Exception EX) {}
        Integer A, B;  // expect: AL210, AL210
    }
    public void m(Integer X_Y) {}
    public Integer late1, late2;
    interface I { void m(Integer ZZ); }
    public Integer prop { get; set { Integer LV = value; } }  // expect: AL210
    transient Integer T_T;
    @testvisible
    Integer okField;
    @TESTVISIBLE static void tv() {}
    @isTest static void t2() {}
    @IsTest(SeeAllData=true) static void t3() {}
    @suppressWarnings('PMD') static void t4() {}
    public enum E2 { aa, B_B }
}
