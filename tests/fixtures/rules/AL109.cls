// PMD: Problematic apex unit test - no runAs calls (1)
@isTest
private class TestRunAs {
   public static testMethod void testNoRunAs() {  // expect: AL109
      Profile p = [SELECT Id FROM Profile WHERE Name='Standard User'];
      User u2 = new User(Alias = 'newUser', Email='newuser@testorg.com',
         EmailEncodingKey='UTF-8', LastName='Testing', LanguageLocaleKey='en_US',
         LocaleSidKey='en_US', ProfileId = p.Id,
         TimeZoneSidKey='America/Los_Angeles', UserName='newuser@testorg.com');
      System.debug('Current User: ' + UserInfo.getUserName());
   }
}
// PMD: ApexUnitTestClassShouldHaveRunAs assumes APEX is case sensitive (0)
@isTest
private class TestRunAs {
   @isTest
   static void testIgnoreCase() {
      Profile p = [SELECT Id FROM Profile WHERE Name='Standard User'];
      User usr = new User(Alias = 'newUser', Email='newuser@testorg.com',
         EmailEncodingKey='UTF-8', LastName='Testing', LanguageLocaleKey='en_US',
         LocaleSidKey='en_US', ProfileId = p.Id,
         TimeZoneSidKey='America/Los_Angeles', UserName='newuser@testorg.com');
      SYSTEM.runAs(usr) {
         System.debug('Current User: ' + UserInfo.getUserName());
      }
   }
}
// PMD: ApexUnitTestClassShouldHaveRunAs normal test case (0)
@isTest
private class TestRunAs {
   public static testMethod void testIgnoreCase() {
      Profile p = [SELECT Id FROM Profile WHERE Name='Standard User'];
      User usr = new User(Alias = 'newUser', Email='newuser@testorg.com',
         EmailEncodingKey='UTF-8', LastName='Testing', LanguageLocaleKey='en_US',
         LocaleSidKey='en_US', ProfileId = p.Id,
         TimeZoneSidKey='America/Los_Angeles', UserName='newuser@testorg.com');
      System.runAs(usr) {
         System.debug('Current User: ' + UserInfo.getUserName());
      }
   }
}
// PMD: ApexUnitTestClassShouldHaveRunAs: Verify use of custom class, negative test (2)
@isTest
public class RunAs {
   public static testMethod void testRunAs() {  // expect: AL109
      MyRunAs.runAs(someUser);
   }
   public static testMethod void testLocalVerify() {  // expect: AL109
      verifyState();
   }
   private static void verifyState() {
   }
}
// PMD: ApexUnitTestClassShouldHaveRunAs  - no runAs calls outside a test class (0)
private class RunAs {
 public static void noRunAs() {
    Profile p = [SELECT Id FROM Profile WHERE Name='Standard User'];
    User u2 = new User(Alias = 'newUser', Email='newuser@testorg.com',
       EmailEncodingKey='UTF-8', LastName='Testing', LanguageLocaleKey='en_US',
       LocaleSidKey='en_US', ProfileId = p.Id,
       TimeZoneSidKey='America/Los_Angeles', UserName='newuser@testorg.com');
    System.debug('Current User: ' + UserInfo.getUserName());
 }
}
// Extra case, checked against PMD 7.30.0.
@IsTest
private class B1 {
    @IsTest
    static void noRunAs() {  // expect: AL109
        foo();
    }
    static testMethod void tm() { System.runAs(u) { } }
    @isTest static void nested() { if (x) { system.RUNAS(u) { } } }
    static void helper() { }
    @IsTest(critical=true)
    class Inner {
        @IsTest static void innerTest() { }  // expect: AL109
    }
    class Inner2 {
        @IsTest static void innerTest2() { }
    }
    @TestSetup static void setup() { }
}
// Extra case, checked against PMD 7.30.0.
public class B2 {
    @IsTest static void notInTestClass() { }
    @Future
    public static void f() { }
    @future(callout=true) static void g() { }
}
