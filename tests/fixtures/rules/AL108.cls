public class AL108 {
    void m(String name) {
        Integer unused = 1; // expect: AL108
        Integer used = 2;
        System.debug(LoggingLevel.INFO, used);
        String a = 'x', b = 'y'; // expect: AL108
        System.debug(LoggingLevel.INFO, a);
        String bound = 'z';
        List<Account> accs = [SELECT Id FROM Account WHERE Name = :bound];
        update accs;
        String dyn = 'q';
        Database.query('SELECT Id FROM Account WHERE Name = :dyn');
        String pre = 'q'; // expect: AL108
        Database.query('SELECT Id FROM Account WHERE Name = :pre_fix');
        Id Name = null; // expect: AL108
        List<Account> soqlFieldOnly = [SELECT Name FROM Account LIMIT 1]; // expect: AL108
        for (Integer i = 0; i < 3; i++) { }
        Account acc = new Account();
        acc.Name = 'x';
        Integer viaField = 1; // expect: AL108
        acc.viaField = 2;
        Integer helper = 1; // expect: AL108
        helper();
    }
}
