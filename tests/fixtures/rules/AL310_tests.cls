class Work {
    public static void live() {}
    public static void testsOnly() {} // expect: AL310
    @TestVisible private static void exposed() {}
    @AuraEnabled public static void entryPoint() {}
    @SuppressWarnings('Unused') public static void suppressed() {}
}
@IsTest class WorkTest {
    @IsTest static void testWork() {
        Work.testsOnly();
        checkWork();
        verify(new Set<Schema.SObjectField>{Account.Name});
    }
    private static void verify(Set<SObjectField> fields) {}
    private static void verify(SObjectField field) {} // expect: AL310
    private static void checkWork() {}
}
class Client {
    public void invoke() { Work.live(); }
}
@IsTest class FakeContext implements Database.BatchableContext, LocalContract {
    interface LocalContract {
        void unused(); // expect: AL310
    }
    public void unused() {} // expect: AL310
    public Id getJobId() { return null; }
    public Id getChildJobId() { return null; }
    public void helper() {} // expect: AL310
}
@IsTest class BusTest {
    class MockBus {
        public void deliver() {} // expect: AL310
        public void prepare() {}
    }
    static MockBus getEventBus() { return new MockBus(); }
    @IsTest static void runTest() {
        getEventBus().prepare();
        System.Test.getEventBus().deliver();
    }
}
