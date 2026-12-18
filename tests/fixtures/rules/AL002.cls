public class Example {
@AuraEnabled public static void run(String input) {
Settings__c.getInstance(input); // expect: AL002
Settings__c.getInstance('default');
}
}
