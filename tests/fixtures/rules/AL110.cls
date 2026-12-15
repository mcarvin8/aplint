// PMD: Problematic apex unit test - no critical or testFor modifier (1)
@isTest
private class OpportunityEODTest {  // expect: AL110
   @isTest
   static void validatesOrgWideBehavior() {
      System.assert(true);
   }
}
// PMD: Apex unit test class using critical=true (0)
@isTest(critical=true)
private class OpportunityEODTest {
   @isTest
   static void validatesOrgWideBehavior() {
      System.assert(true);
   }
}
// PMD: Apex unit test class using critical=true with extra annotation (0)
@Deprecated
@isTest(critical=true)
private class OpportunityEODTest {
   @isTest
   static void validatesOrgWideBehavior() {
      System.assert(true);
   }
}
// PMD: Apex unit test class using testFor (0)
@isTest(testFor='ApexClass:InvoiceEngine, ApexTrigger:InvoiceTrigger')
private class InvoiceDynamicFlowTests {
   @isTest
   static void validatesDynamicInvocationPath() {
      System.assert(true);
   }
}
// PMD: Modifier names are matched case-insensitively, so CRITICAL=true still counts as 'critical' (0)
@isTest(CRITICAL=true)
private class OpportunityEODTest {
   @isTest
   static void validatesOrgWideBehavior() {
      System.assert(true);
   }
}
// PMD: Apex unit test class explicitly setting critical=false is still flagged (1)
@isTest(critical=false)
private class OpportunityEODTest {  // expect: AL110
   @isTest
   static void validatesOrgWideBehavior() {
      System.assert(true);
   }
}
// PMD: Apex unit test class combined with seeAllData, missing critical/testFor (1)
@isTest(seeAllData=false)
private class OpportunityEODTest {  // expect: AL110
   @isTest
   static void validatesOrgWideBehavior() {
      System.assert(true);
   }
}
// PMD: Not a test class - not flagged (0)
private class OpportunityEOD {
   static void run() {
      System.debug('running');
   }
}
// Extra case, checked against PMD 7.30.0.
@IsTest
private class B1 {  // expect: AL110
    @IsTest
    static void noRunAs() {
        foo();
    }
    static testMethod void tm() { System.runAs(u) { } }
    @isTest static void nested() { if (x) { system.RUNAS(u) { } } }
    static void helper() { }
    @IsTest(critical=true)
    class Inner {
        @IsTest static void innerTest() { }
    }
    class Inner2 {
        @IsTest static void innerTest2() { }
    }
    @TestSetup static void setup() { }
}
// Extra case, checked against PMD 7.30.0.
@isTest(testFor='')
private class B3 { }  // expect: AL110
// Extra case, checked against PMD 7.30.0.
@IsTest(Critical=TRUE)
private class B4 { }
