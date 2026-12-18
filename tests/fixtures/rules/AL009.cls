public class Example {
@AuraEnabled public static void run(String input) {
Schema.SObjectType.ContentDistribution.isAccessible(); // expect: AL009
Schema.SObjectType.Account.isAccessible();
}
}
