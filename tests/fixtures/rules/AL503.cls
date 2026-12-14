public class AL503 {
    void m() {
        Schema.DescribeSObjectResult a = Account.SObjectType.getDescribe(); // expect: AL503
        Schema.DescribeSObjectResult b = Account.SObjectType.getDescribe(SObjectDescribeOptions.DEFERRED);
        List<Schema.DescribeSObjectResult> c = Schema.describeSObjects(types); // expect: AL503
        List<Schema.DescribeSObjectResult> d = Schema.describeSObjects(types, SObjectDescribeOptions.DEFERRED);
        Schema.DescribeFieldResult f = Account.Name.getDescribe();
        Schema.DescribeSObjectResult g = Schema.SObjectType.Account.getDescribe(); // expect: AL503
        Schema.DescribeSObjectResult h = Account.SObjectType.getDescribe(Schema.SObjectDescribeOptions.FULL);
        // Like PMD, only a literal `SObjectType` segment marks an SObjectType reference.
        Schema.DescribeSObjectResult i = lookupSObjectType.getDescribe();
    }
}
