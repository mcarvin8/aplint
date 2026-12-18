public class Example {
@AuraEnabled public static void run(String input) {
req.setHeader('Authorization','example-value'); // expect: AL005
req.setHeader('Authorization','{!$Credential.Password}');
}
}
