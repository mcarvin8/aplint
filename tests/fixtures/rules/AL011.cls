public class Example {
@AuraEnabled public static void run(String input) {
String s = '{!API.Session_ID}'; // expect: AL011
String t = 'API.Session_ID';
}
}
