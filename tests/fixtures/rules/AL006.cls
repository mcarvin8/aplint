public class Example {
@AuraEnabled public static void run(String input) {
System.setPassword(uid,'example-value'); // expect: AL006
System.setPassword(uid,'abc'); // expect: AL006
System.setPassword(uid,input + 'suffix'); // expect: AL006
System.setPassword(uid,input);
}
}
