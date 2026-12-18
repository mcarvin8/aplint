public class Example {
@AuraEnabled public static void run(String input) {
String s = UserInfo.getSessionId(); // expect: AL012
req.setHeader('Authorization', 'Bearer ' + System.UserInfo.getSessionId()); // expect: AL012
String t = UserInfo.getUserId();
}
}
