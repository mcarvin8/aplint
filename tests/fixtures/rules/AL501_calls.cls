public class AL501_calls {
    void m(List<Account> accs, Helper helper) {
        for (Account a : accs) {
            helper.query(a);
            Helper.sendEmail(a);
        }
    }
}
