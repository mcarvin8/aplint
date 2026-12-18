public class Example {
@AuraEnabled public static void run(String input) {
System.resetPassword(uid,true); // expect: AL013
System.debug(input);
}
}
