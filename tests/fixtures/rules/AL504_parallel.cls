@IsTest
private class AL504_parallel {
    @IsTest(isParallel=true) static void parallel() { List<Account> a = [SELECT Id FROM Account]; }
}
