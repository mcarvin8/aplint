public class AL504 {
    List<Account> field = [SELECT Id FROM Account]; // expect: AL504
    void m() {
        List<Account> a = [SELECT Id FROM Account]; // expect: AL504
        List<Account> b = [SELECT Id FROM Account WHERE Name = 'x'];
        List<Account> c = [SELECT Id FROM Account LIMIT 1];
        List<Account> d = [SELECT Id, (SELECT Id FROM Contacts) FROM Account LIMIT 5];
        List<Account> e = [SELECT Id, (SELECT Id FROM Contacts WHERE x = 1) FROM Account]; // expect: AL504
        List<List<SObject>> f = [FIND 'x' IN ALL FIELDS RETURNING Account]; // expect: AL504
        List<Account> g = Database.query('SELECT Id FROM Account');
    }
}
