// PMD: all is well (0)
public class Foo1 {
    public static Integer staticProperty { get; set; }
    public Integer instanceProperty { get; set; }
}
// PMD: default is camel case (2)
public class Foo2 {
    public static Integer STATIC_PROPERTY { get; set; }  // expect: AL211
    public Integer INSTANCE_PROPERTY { get; set; }  // expect: AL211
}
// PMD: ignores methods (0)
public class Foo3 {
    public void BAR() { }
}
// Extra case, checked against PMD 7.30.0.
public class P1 {
    @auraenabled public Integer qq { get; set; }
    @AuraEnabled public static Integer SS { get; set; }  // expect: AL211
    static final Integer x = 1;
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
    transient Integer T_T;
    @testvisible
    Integer okField;
    @TESTVISIBLE static void tv() {}
    @isTest static void t2() {}
    @IsTest(SeeAllData=true) static void t3() {}
    @suppressWarnings('PMD') static void t4() {}
    public enum E2 { aa, B_B }
}
