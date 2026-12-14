@IsTest
private class CleanTests {
    @IsTest
    static void bulkUpdatesNames() {
        Account a = new Account(Name = ' x ');
        insert a;
        Clean.bulk(new List<Account>{ a });
        Assert.areEqual('x', [SELECT Name FROM Account WHERE Id = :a.Id].Name, 'name is trimmed');
    }
}
