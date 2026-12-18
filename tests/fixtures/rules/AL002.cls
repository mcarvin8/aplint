public class Example {
    @AuraEnabled public static void run(String input) {
        Settings__c.getInstance(input); // expect: AL002
        Settings__c.getInstance('default');
        String localKey = 'default';
        Settings__c.getInstance(localKey);
        Settings__c.getValues(input);
        Settings__mdt.getInstance(input);
    }
}
