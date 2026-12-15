// PMD: comment should start with two asterisks (1)
/*
 * Foo
 */
public class Foo1 { }  // expect: AL801
// PMD: public test class does not need comment (0)
@isTest
public class Foo2 { }
// PMD: public class should have comment (1)
public class Foo3 { }  // expect: AL801
// PMD: global class should have comment (1)
global class Foo4 { }  // expect: AL801
// PMD: private class does not need comment (0)
private class Foo5 { }
// PMD: class comment should have description (1)
/**
 */
public class Foo6 { }  // expect: AL801
// PMD: correct class comment (0)
/**
 * Foo
 */
public class Foo7 { }
// PMD: correct class comment with annotation (0)
/**
 * Foo
 */
@Deprecated
public class Foo8 { }
// PMD: public interface should have comment (1)
public interface Foo { }  // expect: AL801
// PMD: global interface should have comment (1)
global interface Foo { }  // expect: AL801
// PMD: private interface does not need comment (0)
private interface Foo { }
// PMD: interface comment should have description (1)
/**
 */
public interface Foo { }  // expect: AL801
// PMD: correct interface comment (0)
/**
 * Foo
 */
public interface Foo { }
// PMD: correct interface comment with annotation (0)
/**
 * Foo
 */
@Deprecated
public interface Foo { }
// PMD: public method in interface should have comment (1)
/**
 * My Interface
 */
public interface MyInterface {
    void func();  // expect: AL801
}
// PMD: public method should have comment (1)
/**
 * Foo
 */
public class Foo16 {
    public void bar() { }  // expect: AL801
}
// PMD: global method should have comment (1)
/**
 * Foo
 */
public class Foo17 {
    global void bar() { }  // expect: AL801
}
// PMD: private method does not need comment (0)
/**
 * Foo
 */
public class Foo18 {
    private void bar() { }
}
// PMD: protected method does not need comment (0)
/**
 * Foo
 */
public class Foo19 {
    protected void bar() { }
}
// PMD: public override method does not need comment (0)
/**
 * Foo
 */
public class Foo20 {
    public override void bar() { }
}
// PMD: method comment should have description (1)
/**
 * Foo
 */
public class Foo21 {
    /**
     */
    public void bar() { }  // expect: AL801
}
// PMD: non-void method comment should have return (1)
/**
 * Foo
 */
public class Foo22 {
    /**
     * Bar
     */
    public Object bar() { return null; }  // expect: AL801
}
// PMD: constructor comment does not need return (0)
/**
 * Foo
 */
public class Foo23 {
    /**
     * Foo
     */
    public Foo() { }
}
// PMD: method with param comment should have param (1)
/**
 * Foo
 */
public class Foo24 {
    /**
     * Bar
     */
    public void bar(String foo) { }  // expect: AL801
}
// PMD: params should match method (1)
/**
 * Foo
 */
public class Foo25 {
    /**
     * Bar
     * @param foo1 Foo
     */
    public void bar(String foo) { }  // expect: AL801
}
// PMD: correct void method comment (0)
/**
 * Foo
 */
public class Foo26 {
    /**
     * Bar
     */
    public void bar() { }
}
// PMD: correct non-void method comment (0)
/**
 * Foo
 */
public class Foo27 {
    /**
     * Bar
     * @return Bar
     */
    public Object bar() { return null; }
}
// PMD: correct method with params comment (0)
/**
 * Foo
 */
public class Foo28 {
    /**
     * Bar
     * @param foo1 Foo1
     * @param foo2 Foo2
     */
    public void bar(String foo1, String foo2) { return null; }
}
// PMD: correct method comment with annotation (0)
/**
 * Foo
 */
public class Foo29 {
    /**
     * Bar
     */
    @Deprecated
    public void bar() { }
}
// PMD: public property should have comment (1)
/**
 * Foo
 */
public class Foo30 {
    public Object Bar { get; set; }  // expect: AL801
}
// PMD: global property should have comment (1)
/**
 * Foo
 */
public class Foo31 {
    global Object Bar { get; set; }  // expect: AL801
}
// PMD: private property does not need a comment (0)
/**
 * Foo
 */
public class Foo32 {
    private Object Bar { get; set; }
}
// PMD: protected property does not need a comment (0)
/**
 * Foo
 */
public class Foo33 {
    protected Object Bar { get; set; }
}
// PMD: property comment should have description (1)
/**
 * Foo
 */
public class Foo34 {
    public Object Bar { get; set; }  // expect: AL801
}
// PMD: correct property comment (0)
/**
 * Foo
 */
public class Foo35 {
    /**
     * Bar
     */
    public Object Bar { get; set; }
}
// PMD: correct property comment with annotation (0)
/**
 * Foo
 */
public class Foo36 {
    /**
     * Bar
     */
    @Deprecated
    public Object Bar { get; set; }
}
// PMD: #1783 correct comments for constructor and inner class (0)
/**
 * Foo
 */
public class Foo37 {
    /**
     * Foo
     */
    public Foo() {
    }
    /**
     * Bar
     */
    public class Bar {
    }
}
// PMD: #1783 correct comments for constructor and inner class - false negative (1)
/**
 * Foo
 */
public class Foo38 {
    /**
     * Foo
     */
    public Foo() {
    }
    public class Bar {  // expect: AL801
    }
}
// PMD: #3566 [apex] ApexDoc: Verify use of reportMissingDescription, negative test unspecified/default (2)
/**
 */
public class Foo39 {  // expect: AL801
    /**
     */
    public Foo() {  // expect: AL801
    }
}
// PMD: No comment required for static initializer blocks (0)
/**
 * My Class
 */
public class MyClass {
  static {
    Test = 1;
  }
}
// PMD: Misplaced formal comment for static initializer blocks (0)
/**
 * My Class
 */
public class MyClass {
  /**
   * Missing description... but that's no problem. Fields are not considered (yet) by ApexDoc.
   */
  public static Integer Test;
  static {
    Test = 1;
  }
}
// PMD: [apex] ApexDoc false-positive for the first method of an annotated Apex class #4774 (0)
/**
 * rest service
 */
@RestResource(urlMapping='/api/v1/get/*')
global without sharing class TestService {
    /**
     * Bar
     */
    public void bar() { return; }
}
// PMD: method with params but missing main description (1)
/**
 * Foo
 */
public class Foo43 {
    /**
     * @param accountName The account name
     */
    public void createAccount(String accountName) { }  // expect: AL801
}
// PMD: method with return but missing main description (1)
/**
 * Foo
 */
public class Foo44 {
    /**
     * @return The created account
     */
    public Account createAccount() { return null; }  // expect: AL801
}
// PMD: method with params and return but missing main description (1)
/**
 * Foo
 */
public class Foo45 {
    /**
     * @param accountName The account name
     * @param industry The industry
     * @return The newly created Account
     */
    public Account createAccount(String accountName, String industry) { return null; }  // expect: AL801
}
// PMD: method with complete documentation including main description (0)
/**
 * Foo
 */
public class Foo46 {
    /**
     * Creates a new Account sObject with the given name and industry.
     * @param accountName The desired name for the new account. Cannot be null or empty.
     * @param industry The industry classification for the new account.
     * @return The newly created Account sObject with its ID populated.
     */
    public Account createAccount(String accountName, String industry) { return null; }
}
