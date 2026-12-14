@IsTest
private class AL101 {
    @IsTest static void noAssert() { insert new Account(Name = 'x'); } // expect: AL101
    static testMethod void legacyNoAssert() { doWork(); } // expect: AL101
    @IsTest static void systemAssert() { System.assertEquals(1, 1, 'msg'); }
    @IsTest static void assertClass() { Assert.isTrue(true, 'msg'); }
    @IsTest static void systemAssertClass() { System.Assert.areEqual(1, 1, 'msg'); }
    @IsTest static void nested() { if (true) { System.assert(true, 'msg'); } }
    @TestSetup static void setup() { insert new Account(Name = 'x'); }
    @IsTest static void onlyDebug() { System.debug('x'); } // expect: AL101
    @IsTest static void onlySchedule() { System.schedule('j', '0 0 * * * ?', new Job()); } // expect: AL101
    static void helper() { }
}
