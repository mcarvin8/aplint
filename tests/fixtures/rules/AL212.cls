// PMD: AuraEnabled PascalCase is correct (0)
public class Foo1 {
    @AuraEnabled
    public static void bar(Boolean b) {
        // do something
    }
}
// PMD: AuraEnabled lowercase is incorrect (1)
public class Foo2 {
    @auraenabled  // expect: AL212
    public static void bar(Boolean b) {
        // do something
    }
}
// PMD: Deprecated PascalCase is correct (0)
public class Foo3 {
    @Deprecated
    public static void bar() {
        // do something
    }
}
// PMD: Deprecated lowercase is incorrect (1)
public class Foo4 {
    @deprecated  // expect: AL212
    public static void bar() {
        // do something
    }
}
// PMD: Future PascalCase is correct (0)
public class Foo5 {
    @Future
    public static void bar() {
        // do something
    }
}
// PMD: Future lowercase is incorrect (1)
public class Foo6 {
    @future  // expect: AL212
    public static void bar() {
        // do something
    }
}
// PMD: InvocableMethod PascalCase is correct (0)
public class Foo7 {
    @InvocableMethod
    public static void bar() {
        // do something
    }
}
// PMD: InvocableMethod lowercase is incorrect (1)
public class Foo8 {
    @invocablemethod  // expect: AL212
    public static void bar() {
        // do something
    }
}
// PMD: InvocableVariable PascalCase is correct (0)
public class Foo9 {
    @InvocableVariable
    public String myVar;
}
// PMD: InvocableVariable lowercase is incorrect (1)
public class Foo10 {
    @invocablevariable  // expect: AL212
    public String myVar;
}
// PMD: InvocableVariable lowercase is incorrect for multiple fields (1)
public class Foo11 {
    @invocablevariable  // expect: AL212
    public String myVar1, myVar2;
}
// PMD: IsTest PascalCase is correct (0)
@IsTest
public class Foo12 {
    public static void bar() {
        // do something
    }
}
// PMD: IsTest lowercase is incorrect (1)
@istest  // expect: AL212
public class Foo13 {
    public static void bar() {
        // do something
    }
}
// PMD: JsonAccess PascalCase is correct (0)
@JsonAccess
public class Foo14 {
    public static void bar() {
        // do something
    }
}
// PMD: JsonAccess lowercase is incorrect (1)
@jsonaccess  // expect: AL212
public class Foo15 {
    public static void bar() {
        // do something
    }
}
// PMD: NamespaceAccessible PascalCase is correct (0)
@NamespaceAccessible
public class Foo16 {
    public static void bar() {
        // do something
    }
}
// PMD: NamespaceAccessible lowercase is incorrect (1)
@namespaceaccessible  // expect: AL212
public class Foo17 {
    public static void bar() {
        // do something
    }
}
// PMD: ReadOnly PascalCase is correct (0)
@ReadOnly
public class Foo18 {
    public static void bar() {
        // do something
    }
}
// PMD: ReadOnly lowercase is incorrect (1)
@readonly  // expect: AL212
public class Foo19 {
    public static void bar() {
        // do something
    }
}
// PMD: RemoteAction PascalCase is correct (0)
public class Foo20 {
    @RemoteAction
    public static void bar() {
        // do something
    }
}
// PMD: RemoteAction lowercase is incorrect (1)
public class Foo21 {
    @remoteaction  // expect: AL212
    public static void bar() {
        // do something
    }
}
// PMD: SuppressWarnings PascalCase is correct (0)
@SuppressWarnings
public class Foo22 {
    public static void bar() {
        // do something
    }
}
// PMD: SuppressWarnings lowercase is incorrect (1)
@suppresswarnings  // expect: AL212
public class Foo23 {
    public static void bar() {
        // do something
    }
}
// PMD: TestSetup PascalCase is correct (0)
public class Foo24 {
    @TestSetup
    public static void bar() {
        // do something
    }
}
// PMD: TestSetup lowercase is incorrect (1)
public class Foo25 {
    @testsetup  // expect: AL212
    public static void bar() {
        // do something
    }
}
// PMD: TestVisible PascalCase is correct (0)
public class Foo26 {
    @TestVisible
    private static void bar() {
        // do something
    }
}
// PMD: TestVisible lowercase is incorrect (1)
public class Foo27 {
    @testvisible  // expect: AL212
    private static void bar() {
        // do something
    }
}
// PMD: RestResource PascalCase is correct (0)
@RestResource(urlMapping='/yourUrl')
public class Foo28 {
    public static void bar() {
        // do something
    }
}
// PMD: RestResource lowercase is incorrect (1)
@restresource(urlMapping='/yourUrl')  // expect: AL212
public class Foo29 {
    public static void bar() {
        // do something
    }
}
// PMD: HttpDelete PascalCase is correct (0)
@RestResource(urlMapping='/yourUrl')
public class Foo30 {
    @HttpDelete
    public static void bar() {
        // do something
    }
}
// PMD: HttpDelete lowercase is incorrect (1)
@RestResource(urlMapping='/yourUrl')
public class Foo31 {
    @httpdelete  // expect: AL212
    public static void bar() {
        // do something
    }
}
// PMD: HttpGet PascalCase is correct (0)
@RestResource(urlMapping='/yourUrl')
public class Foo32 {
    @HttpGet
    public static void bar() {
        // do something
    }
}
// PMD: HttpGet lowercase is incorrect (1)
@RestResource(urlMapping='/yourUrl')
public class Foo33 {
    @httpget  // expect: AL212
    public static void bar() {
        // do something
    }
}
// PMD: HttpPatch PascalCase is correct (0)
@RestResource(urlMapping='/yourUrl')
public class Foo34 {
    @HttpPatch
    public static void bar() {
        // do something
    }
}
// PMD: HttpPatch lowercase is incorrect (1)
@RestResource(urlMapping='/yourUrl')
public class Foo35 {
    @httppatch  // expect: AL212
    public static void bar() {
        // do something
    }
}
// PMD: HttpPost PascalCase is correct (0)
@RestResource(urlMapping='/yourUrl')
public class Foo36 {
    @HttpPost
    public static void bar() {
        // do something
    }
}
// PMD: HttpPost lowercase is incorrect (1)
@RestResource(urlMapping='/yourUrl')
public class Foo37 {
    @httppost  // expect: AL212
    public static void bar() {
        // do something
    }
}
// PMD: HttpPut PascalCase is correct (0)
@RestResource(urlMapping='/yourUrl')
public class Foo38 {
    @HttpPut
    public static void bar() {
        // do something
    }
}
// PMD: HttpPut lowercase is incorrect (1)
@RestResource(urlMapping='/yourUrl')
public class Foo39 {
    @httpput  // expect: AL212
    public static void bar() {
        // do something
    }
}
// PMD: Invalid annotation on class is ignored (0)
@nonexistent
public class Foo40 {
    public static void bar() {
        // do something
    }
}
// PMD: Invalid annotation on method is ignored (0)
public class Foo41 {
    @nonexistent
    public static void bar() {
        // do something
    }
}
// Extra case, checked against PMD 7.30.0.
public class P1 {
    @auraenabled public Integer qq { get; set; }  // expect: AL212
    @AuraEnabled public static Integer SS { get; set; }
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
    @testvisible  // expect: AL212
    Integer okField;
    @TESTVISIBLE static void tv() {}  // expect: AL212
    @isTest static void t2() {}  // expect: AL212
    @IsTest(SeeAllData=true) static void t3() {}
    @suppressWarnings('PMD') static void t4() {}
    public enum E2 { aa, B_B }
}
