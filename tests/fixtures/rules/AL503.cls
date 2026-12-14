public class AL503 {
    void m() {
        Schema.DescribeSObjectResult a = Account.SObjectType.getDescribe(); // expect: AL503
        Schema.DescribeSObjectResult b = Account.SObjectType.getDescribe(SObjectDescribeOptions.DEFERRED);
        List<Schema.DescribeSObjectResult> c = Schema.describeSObjects(types); // expect: AL503
        List<Schema.DescribeSObjectResult> d = Schema.describeSObjects(types, SObjectDescribeOptions.DEFERRED);
        Schema.DescribeFieldResult f = Account.Name.getDescribe();
    }
}
