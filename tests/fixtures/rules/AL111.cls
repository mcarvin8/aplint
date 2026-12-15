// PMD: Problematic apex method - @Future annotation should be avoided (1)
public class FutureExample {
    @Future  // expect: AL111
    public static void futureMethod(String accountId) {
        Account acc = [SELECT Id, Name FROM Account WHERE Id = :accountId];
    }
}
// PMD: Multiple @Future methods should be detected (2)
public class MultipleFutureExample {
    @Future  // expect: AL111
    public static void futureMethod1(String accountId) {
        Account acc = [SELECT Id FROM Account WHERE Id = :accountId];
    }
    @Future  // expect: AL111
    public static void futureMethod2(String contactId) {
        Contact con = [SELECT Id FROM Contact WHERE Id = :contactId];
    }
}
// PMD: Test case insensitivity - @future in lowercase should be detected (1)
public class FutureExample {
    @future  // expect: AL111
    public static void futureMethod(String accountId) {
        Account acc = [SELECT Id, Name FROM Account WHERE Id = :accountId];
    }
}
// PMD: Test case insensitivity - @FUTURE in uppercase should be detected (1)
public class FutureExample {
    @FUTURE  // expect: AL111
    public static void futureMethod(String accountId) {
        Account acc = [SELECT Id, Name FROM Account WHERE Id = :accountId];
    }
}
// PMD: @Future with callout parameter should be detected (1)
public class FutureCalloutExample {
    @Future(callout=true)  // expect: AL111
    public static void futureMethod(String accountId) {
        // Make HTTP callout
    }
}
// PMD: Recommended Queueable implementation should not be flagged (0)
public class QueueableExample implements Queueable {
    private String accountId;
    public QueueableExample(String accountId) {
        this.accountId = accountId;
    }
    public void execute(QueueableContext context) {
        Account acc = [SELECT Id, Name FROM Account WHERE Id = :accountId];
    }
}
// PMD: Regular methods without @Future should not be flagged (0)
public class RegularExample {
    public static void regularMethod(String accountId) {
        Account acc = [SELECT Id, Name FROM Account WHERE Id = :accountId];
    }
    public void instanceMethod() {
        System.debug('Hello');
    }
}
// PMD: Methods with other annotations should not be flagged (0)
public class OtherAnnotationsExample {
    @AuraEnabled
    public static void auraMethod(String accountId) {
        Account acc = [SELECT Id, Name FROM Account WHERE Id = :accountId];
    }
    @IsTest
    public static void myTestMethod() {
        System.assert(true);
    }
}
// PMD: Mixed scenario - @Future should be flagged, Queueable should not (1)
public class MixedExample {
    @Future  // expect: AL111
    public static void futureMethod(String accountId) {
        Account acc = [SELECT Id, Name FROM Account WHERE Id = :accountId];
    }
}
// PMD: @Future annotation on methods with different access modifiers (2)
public class FutureAccessModifiers {
    @Future  // expect: AL111
    public static void publicFutureMethod(String id) {
    }
    @Future  // expect: AL111
    global static void globalFutureMethod(String id) {
    }
}
// Extra case, checked against PMD 7.30.0.
public class B2 {
    @IsTest static void notInTestClass() { }
    @Future  // expect: AL111
    public static void f() { }
    @future(callout=true) static void g() { }  // expect: AL111
}
