public class AL205 {
    void m(List<Account> accs) {
        for (Integer i = 0; i < 3; i++) doIt(); // expect: AL205
        for (Account a : accs) doIt(); // expect: AL205
        for (Account a : accs) { doIt(); }
    }
}
