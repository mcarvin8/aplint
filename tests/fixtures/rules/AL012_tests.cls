@IsTest
private class ExampleTest {
    static void helper() {
        String value = UserInfo.getSessionId();
    }
    @IsTest static void sample() {
        helper();
    }
}
