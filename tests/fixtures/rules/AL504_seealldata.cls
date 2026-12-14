@IsTest(SeeAllData=true)
private class AL504_seealldata {
    @IsTest static void inherits() { List<Account> a = [SELECT Id FROM Account]; } // expect: AL504
    @IsTest(SeeAllData=false) static void overrides() { List<Account> a = [SELECT Id FROM Account]; }
}
