@IsTest
private class AL504_tests {
    @IsTest static void isolated() { List<Account> a = [SELECT Id FROM Account]; }
    @IsTest(SeeAllData=true) static void orgData() { List<Account> a = [SELECT Id FROM Account]; } // expect: AL504
    static void helper() { List<Account> a = [SELECT Id FROM Account]; } // expect: AL504
}
