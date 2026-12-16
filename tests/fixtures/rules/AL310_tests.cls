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
