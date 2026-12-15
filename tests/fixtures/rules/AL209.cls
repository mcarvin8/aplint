// PMD: all is well (0)
public class Foo1 {
    public Foo(final Integer finalMethodParameter, Integer methodParameter) { }
}
// PMD: default is camel case (2)
public class Foo2 {
    public Foo(final Integer FINAL_METHOD_PARAMETER, Integer METHOD_PARAMETER) { }  // expect: AL209, AL209
}
// PMD: ignores null parameter names (0)
public with sharing class MyException extends Exception { }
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
    public void m(Integer X_Y) {}  // expect: AL209
    public Integer late1, late2;
    interface I { void m(Integer ZZ); }  // expect: AL209
    public Integer prop { get; set { Integer LV = value; } }
    transient Integer T_T;
    @testvisible
    Integer okField;
    @TESTVISIBLE static void tv() {}
    @isTest static void t2() {}
    @IsTest(SeeAllData=true) static void t3() {}
    @suppressWarnings('PMD') static void t4() {}
    public enum E2 { aa, B_B }
}
// Extra case, checked against PMD 7.30.0.
public interface P5 {
    void m(Integer A_B);  // expect: AL209
}
