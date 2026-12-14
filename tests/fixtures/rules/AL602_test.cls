@IsTest
private class AL602_test {
    @IsTest static void m() { insert new Account(Name = 'x'); }
    public class Mock { void m(Account a) { insert a; } }
}
