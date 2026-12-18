public class Example {
@AuraEnabled public static void run(String input) {
List<Account> rows = [SELECT Id FROM Account WITH SECURITY_ENFORCED]; // expect: AL010
List<Account> other = [SELECT Id FROM Account];
}
}
