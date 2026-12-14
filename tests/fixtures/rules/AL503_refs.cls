public class AL503_refs {
    void m(Wrapper foo) {
        Schema.DescribeSObjectResult a = SObjectType.Account.getDescribe(); // expect: AL503
        Schema.DescribeSObjectResult b = Account.SObjectType.getDescribe(foo.bar); // expect: AL503
    }
}
