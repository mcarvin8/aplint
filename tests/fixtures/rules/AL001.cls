public class Example {
@AuraEnabled public static void run(String input) {
FeatureManagement.changeProtection('A','B','Unprotected'); // expect: AL001
FeatureManagement.changeProtection('A','B','Protected');
}
}
