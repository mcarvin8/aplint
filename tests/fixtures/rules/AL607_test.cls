@IsTest
private class AL607_test {
    @IsTest static void t() { insert new Account(); List<Account> a = [SELECT Id FROM Account]; }
}
